//! RAG chunk persistence, SQLite FTS5 (BM25), and cosine vector search.

use crate::SqliteStore;
use rusqlite::{params, OptionalExtension};
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct StoredRagChunk {
    pub id: String,
    pub path: String,
    pub chunk_index: usize,
    pub brand: String,
    pub title: String,
    pub summary: String,
    pub os_version: String,
    pub category: String,
    pub command_type: String,
    pub target_model: String,
    pub content_hash: String,
    pub text: String,
    pub embedding: Vec<f32>,
}

#[derive(Debug, Clone)]
pub struct RagSearchHitRow {
    pub path: String,
    pub text: String,
    pub brand: String,
    pub chunk_index: usize,
    pub distance: f32,
}

#[derive(Debug, Clone)]
pub struct RagDocumentChunkRow {
    pub path: String,
    pub text: String,
    pub chunk_index: usize,
    pub title: String,
    pub summary: String,
}

fn encode_f32_le(values: &[f32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(values.len() * 4);
    for v in values {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

fn decode_f32_le(bytes: &[u8]) -> Vec<f32> {
    let mut out = Vec::with_capacity(bytes.len() / 4);
    let (chunks, _) = bytes.as_chunks::<4>();
    for chunk in chunks {
        out.push(f32::from_le_bytes(*chunk));
    }
    out
}

pub fn cosine_distance(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() || a.is_empty() {
        return 1.0;
    }
    let mut dot = 0.0f32;
    let mut norm_a = 0.0f32;
    let mut norm_b = 0.0f32;
    for (x, y) in a.iter().zip(b.iter()) {
        dot += x * y;
        norm_a += x * x;
        norm_b += y * y;
    }
    let denom = norm_a.sqrt() * norm_b.sqrt();
    if denom <= f32::EPSILON {
        1.0
    } else {
        (1.0 - (dot / denom)).clamp(0.0, 2.0)
    }
}

/// Sanitize arbitrary user text (including Japanese and CLI punctuation) into a
/// safe SQLite FTS5 `MATCH` expression using quoted OR terms.
pub fn build_fts5_query(raw: &str) -> Option<String> {
    let mut terms: Vec<String> = Vec::new();
    let mut current = String::new();
    for ch in raw.chars() {
        if ch.is_alphanumeric() || ch == '_' || ch == '-' || ch == '.' || ch == '/' {
            current.push(ch);
        } else if !current.is_empty() {
            terms.push(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        terms.push(current);
    }
    // Deduplicate while preserving order, skip single-char noise unless it's all we have.
    let mut seen = std::collections::HashSet::new();
    let mut filtered = Vec::new();
    for t in &terms {
        let key = t.to_lowercase();
        if t.chars().count() >= 2 && seen.insert(key) {
            filtered.push(t.replace('"', "\"\""));
        }
    }
    if filtered.is_empty() {
        for t in &terms {
            let key = t.to_lowercase();
            if !t.is_empty() && seen.insert(key) {
                filtered.push(t.replace('"', "\"\""));
            }
        }
    }
    if filtered.is_empty() {
        return None;
    }
    Some(
        filtered
            .into_iter()
            .take(16)
            .map(|t| format!("\"{t}\""))
            .collect::<Vec<_>>()
            .join(" OR "),
    )
}

impl SqliteStore {
    /// Atomically replace all chunks and FTS5 index entries for `path`.
    pub fn replace_rag_document(
        &self,
        path: &str,
        chunks: &[StoredRagChunk],
    ) -> Result<(), String> {
        self.with_transaction(|conn| {
            conn.execute("DELETE FROM rag_chunks_fts WHERE path = ?1", params![path])
                .map_err(|e| format!("Failed to clear old FTS entries for {path}: {e}"))?;
            conn.execute("DELETE FROM rag_chunks WHERE path = ?1", params![path])
                .map_err(|e| format!("Failed to clear old RAG chunks for {path}: {e}"))?;

            let mut insert_chunk = conn
                .prepare(
                    "INSERT INTO rag_chunks (
                        id, path, chunk_index, brand, title, summary,
                        os_version, category, command_type, target_model,
                        content_hash, text, embedding_blob, embedding_dim, schema_version
                    ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, 1)",
                )
                .map_err(|e| e.to_string())?;
            let mut insert_fts = conn
                .prepare(
                    "INSERT INTO rag_chunks_fts (chunk_id, path, brand, title, text)
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                )
                .map_err(|e| e.to_string())?;

            for chunk in chunks {
                let blob = if chunk.embedding.is_empty() {
                    None
                } else {
                    Some(encode_f32_le(&chunk.embedding))
                };
                insert_chunk
                    .execute(params![
                        chunk.id,
                        chunk.path,
                        chunk.chunk_index as i64,
                        chunk.brand,
                        chunk.title,
                        chunk.summary,
                        chunk.os_version,
                        chunk.category,
                        chunk.command_type,
                        chunk.target_model,
                        chunk.content_hash,
                        chunk.text,
                        blob,
                        chunk.embedding.len() as i64,
                    ])
                    .map_err(|e| format!("Failed to insert RAG chunk for {path}: {e}"))?;
                insert_fts
                    .execute(params![
                        chunk.id,
                        chunk.path,
                        chunk.brand,
                        chunk.title,
                        chunk.text,
                    ])
                    .map_err(|e| format!("Failed to index RAG chunk in FTS5 for {path}: {e}"))?;
            }
            Ok(())
        })
    }

    /// Retrieve top-`limit` nearest vector candidates using cosine distance.
    pub fn search_rag_vectors(
        &self,
        embedding: &[f32],
        brand: Option<&str>,
        limit: usize,
    ) -> Result<Vec<RagSearchHitRow>, String> {
        if embedding.is_empty() || limit == 0 {
            return Ok(Vec::new());
        }
        let dim = embedding.len() as i64;
        self.with_conn(|conn| {
            let mut results = Vec::new();
            let mut collect = |rows: &mut rusqlite::Rows<'_>| -> Result<(), String> {
                while let Some(row) = rows.next().map_err(|e| e.to_string())? {
                    let blob: Option<Vec<u8>> = row.get(4).map_err(|e| e.to_string())?;
                    let Some(blob) = blob else { continue };
                    let vec = decode_f32_le(&blob);
                    let distance = cosine_distance(embedding, &vec);
                    results.push(RagSearchHitRow {
                        path: row.get(0).map_err(|e| e.to_string())?,
                        text: row.get(1).map_err(|e| e.to_string())?,
                        brand: row.get(2).map_err(|e| e.to_string())?,
                        chunk_index: row.get::<_, i64>(3).map_err(|e| e.to_string())? as usize,
                        distance,
                    });
                }
                Ok(())
            };
            if let Some(brand) = brand {
                let mut stmt = conn
                    .prepare(
                        "SELECT path, text, brand, chunk_index, embedding_blob
                         FROM rag_chunks
                         WHERE brand = ?1 AND embedding_dim = ?2 AND embedding_blob IS NOT NULL",
                    )
                    .map_err(|e| e.to_string())?;
                let mut rows = stmt.query(params![brand, dim]).map_err(|e| e.to_string())?;
                collect(&mut rows)?;
            } else {
                let mut stmt = conn
                    .prepare(
                        "SELECT path, text, brand, chunk_index, embedding_blob
                         FROM rag_chunks
                         WHERE embedding_dim = ?1 AND embedding_blob IS NOT NULL",
                    )
                    .map_err(|e| e.to_string())?;
                let mut rows = stmt.query(params![dim]).map_err(|e| e.to_string())?;
                collect(&mut rows)?;
            }
            results.sort_by(|a, b| a.distance.total_cmp(&b.distance));
            results.truncate(limit);
            Ok(results)
        })
    }

    /// Retrieve BM25-ranked candidates from SQLite FTS5.
    pub fn search_rag_lexical(
        &self,
        query: &str,
        brand: Option<&str>,
        limit: usize,
    ) -> Result<Vec<RagSearchHitRow>, String> {
        if limit == 0 {
            return Ok(Vec::new());
        }
        let Some(fts_query) = build_fts5_query(query) else {
            return Ok(Vec::new());
        };
        self.with_conn(|conn| {
            let mut out = Vec::new();
            let mut collect = |rows: &mut rusqlite::Rows<'_>| -> Result<(), String> {
                while let Some(row) = rows.next().map_err(|e| e.to_string())? {
                    let bm25: f64 = row.get(4).unwrap_or(0.0);
                    // FTS5 bm25() returns smaller (more negative) values for better matches.
                    let distance = (1.0 / (1.0 + (-bm25).max(0.0))) as f32;
                    out.push(RagSearchHitRow {
                        path: row.get(0).map_err(|e| e.to_string())?,
                        text: row.get(1).map_err(|e| e.to_string())?,
                        brand: row.get(2).map_err(|e| e.to_string())?,
                        chunk_index: row.get::<_, i64>(3).map_err(|e| e.to_string())? as usize,
                        distance,
                    });
                }
                Ok(())
            };
            if let Some(brand) = brand {
                let mut stmt = conn
                    .prepare(
                        "SELECT c.path, c.text, c.brand, c.chunk_index, bm25(rag_chunks_fts)
                         FROM rag_chunks_fts
                         JOIN rag_chunks c ON c.id = rag_chunks_fts.chunk_id
                         WHERE rag_chunks_fts MATCH ?1 AND c.brand = ?2
                         ORDER BY bm25(rag_chunks_fts) ASC
                         LIMIT ?3",
                    )
                    .map_err(|e| format!("SQLite FTS5 search failed: {e}"))?;
                let mut rows = stmt
                    .query(params![fts_query, brand, limit as i64])
                    .map_err(|e| format!("SQLite FTS5 search failed: {e}"))?;
                collect(&mut rows)?;
            } else {
                let mut stmt = conn
                    .prepare(
                        "SELECT c.path, c.text, c.brand, c.chunk_index, bm25(rag_chunks_fts)
                         FROM rag_chunks_fts
                         JOIN rag_chunks c ON c.id = rag_chunks_fts.chunk_id
                         WHERE rag_chunks_fts MATCH ?1
                         ORDER BY bm25(rag_chunks_fts) ASC
                         LIMIT ?2",
                    )
                    .map_err(|e| format!("SQLite FTS5 search failed: {e}"))?;
                let mut rows = stmt
                    .query(params![fts_query, limit as i64])
                    .map_err(|e| format!("SQLite FTS5 search failed: {e}"))?;
                collect(&mut rows)?;
            }
            Ok(out)
        })
    }

    /// Fallback substring search for CJK queries where unicode61 tokenization
    /// doesn't segment contiguous Japanese words.
    pub fn search_rag_substring(
        &self,
        terms: &[String],
        brand: Option<&str>,
        limit: usize,
    ) -> Result<Vec<RagSearchHitRow>, String> {
        if terms.is_empty() || limit == 0 {
            return Ok(Vec::new());
        }
        self.with_conn(|conn| {
            let mut rows_out = Vec::new();
            let lowered: Vec<String> = terms.iter().map(|t| t.to_lowercase()).collect();
            let sql = if brand.is_some() {
                "SELECT path, text, brand, title, chunk_index FROM rag_chunks WHERE brand = ?1"
            } else {
                "SELECT path, text, brand, title, chunk_index FROM rag_chunks"
            };
            let mut stmt = conn.prepare(sql).map_err(|e| e.to_string())?;
            let mut rows = if let Some(b) = brand {
                stmt.query(params![b]).map_err(|e| e.to_string())?
            } else {
                stmt.query([]).map_err(|e| e.to_string())?
            };
            while let Some(row) = rows.next().map_err(|e| e.to_string())? {
                let path: String = row.get(0).map_err(|e| e.to_string())?;
                let text: String = row.get(1).map_err(|e| e.to_string())?;
                let chunk_brand: String = row.get(2).map_err(|e| e.to_string())?;
                let title: String = row.get(3).map_err(|e| e.to_string())?;
                let chunk_index: i64 = row.get(4).map_err(|e| e.to_string())?;
                let hay = format!("{path}\n{title}\n{text}").to_lowercase();
                let mut hits = 0usize;
                for term in &lowered {
                    if hay.contains(term.as_str()) {
                        hits += 1;
                    }
                }
                if hits > 0 {
                    let ratio = hits as f32 / lowered.len() as f32;
                    rows_out.push(RagSearchHitRow {
                        path,
                        text,
                        brand: chunk_brand,
                        chunk_index: chunk_index as usize,
                        distance: (1.0 - ratio).clamp(0.0, 1.0),
                    });
                }
            }
            rows_out.sort_by(|a, b| a.distance.total_cmp(&b.distance));
            rows_out.truncate(limit);
            Ok(rows_out)
        })
    }

    pub fn rag_document_chunks(&self, path: &str) -> Result<Vec<RagDocumentChunkRow>, String> {
        self.with_conn(|conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT path, text, chunk_index, title, summary
                     FROM rag_chunks
                     WHERE path = ?1
                     ORDER BY chunk_index ASC",
                )
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map(params![path], |row| {
                    Ok(RagDocumentChunkRow {
                        path: row.get(0)?,
                        text: row.get(1)?,
                        chunk_index: row.get::<_, i64>(2)? as usize,
                        title: row.get(3)?,
                        summary: row.get(4)?,
                    })
                })
                .map_err(|e| e.to_string())?;
            rows.collect::<Result<Vec<_>, _>>()
                .map_err(|e| e.to_string())
        })
    }

    pub fn rag_document_hash(&self, path: &str) -> Result<Option<String>, String> {
        self.with_conn(|conn| {
            conn.query_row(
                "SELECT content_hash FROM rag_chunks WHERE path = ?1 AND chunk_index = 0 LIMIT 1",
                params![path],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map_err(|e| e.to_string())
            .map(|opt| opt.filter(|s| !s.is_empty()))
        })
    }

    pub fn rag_document_hashes(&self) -> Result<HashMap<String, String>, String> {
        self.with_conn(|conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT path, content_hash FROM rag_chunks
                     WHERE chunk_index = 0 AND content_hash != ''",
                )
                .map_err(|e| e.to_string())?;
            let mut rows = stmt.query([]).map_err(|e| e.to_string())?;
            let mut hashes = HashMap::new();
            while let Some(row) = rows.next().map_err(|e| e.to_string())? {
                let path: String = row.get(0).map_err(|e| e.to_string())?;
                let hash: String = row.get(1).map_err(|e| e.to_string())?;
                hashes.insert(path, hash);
            }
            Ok(hashes)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rag_fts5_and_vector_search_roundtrip() {
        let store = SqliteStore::in_memory().unwrap();
        store
            .replace_rag_document(
                "nw-docs/fitelnet/vlan.md",
                &[StoredRagChunk {
                    id: "c1".into(),
                    path: "nw-docs/fitelnet/vlan.md".into(),
                    chunk_index: 0,
                    brand: "furukawa_fitelnet".into(),
                    title: "FITELnet F220 VLAN".into(),
                    summary: "Access VLAN setup".into(),
                    os_version: "".into(),
                    category: "vlan".into(),
                    command_type: "config".into(),
                    target_model: "F220".into(),
                    content_hash: "abc".into(),
                    text: "switchport access vlan 10".into(),
                    embedding: vec![1.0, 0.0, 0.0],
                }],
            )
            .unwrap();
        let lex = store
            .search_rag_lexical("switchport vlan", Some("furukawa_fitelnet"), 10)
            .unwrap();
        assert_eq!(lex.len(), 1);
        assert_eq!(lex[0].path, "nw-docs/fitelnet/vlan.md");

        let vec_hits = store
            .search_rag_vectors(&[0.9, 0.1, 0.0], Some("furukawa_fitelnet"), 10)
            .unwrap();
        assert_eq!(vec_hits.len(), 1);
        assert!(vec_hits[0].distance < 0.05);

        let hashes = store.rag_document_hashes().unwrap();
        assert_eq!(
            hashes.get("nw-docs/fitelnet/vlan.md").map(String::as_str),
            Some("abc")
        );
    }
}
