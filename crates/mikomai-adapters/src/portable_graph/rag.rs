use super::{types::*, PortableGraph};
use serde_json::json;

pub(super) fn stable_rag_id(value: &str) -> String {
    let hash = value.bytes().fold(0xcbf29ce484222325_u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3)
    });
    format!("{hash:016x}")
}

impl PortableGraph {
    /// Replace all chunks for a document in the same database used for graph
    /// observations. Chunk record IDs match the previous desktop runtime's
    /// stable FNV-1a path/index IDs.
    pub async fn replace_rag_document(
        &self,
        path: &str,
        chunks: &[RagChunkRecord],
    ) -> Result<(), String> {
        #[cfg(unix)]
        if let Some(socket) = &self.remote {
            return socket
                .call("replace_rag_document", json!({"path":path,"chunks":chunks}))
                .await;
        }

        for chunk in chunks {
            if chunk.path != path {
                return Err(format!("RAG chunk path mismatch while storing {path}"));
            }
            if chunk.embedding.len() != 1024 {
                return Err(format!(
                    "RAG embedding for {path} must contain 1024 values (got {})",
                    chunk.embedding.len()
                ));
            }
        }
        self.db
            .query("DELETE rag_chunk WHERE path = $path;")
            .bind(("path", path.to_owned()))
            .await
            .map_err(|e| format!("Failed to replace existing chunks for {path}: {e}"))?;
        for chunk in chunks {
            let mut record = serde_json::to_value(chunk).map_err(|e| e.to_string())?;
            record["schema_version"] = serde_json::json!(1);
            let id = stable_rag_id(&format!("{}:{}", chunk.path, chunk.chunk_index));
            self.db
                .query("UPSERT type::record('rag_chunk', $id) CONTENT $record;")
                .bind(("id", id))
                .bind(("record", record))
                .await
                .map_err(|e| format!("Failed to ingest {path}: {e}"))?;
        }
        Ok(())
    }

    /// Retrieve up to the previous runtime's 30 nearest vector candidates.
    pub async fn search_rag_vectors(
        &self,
        embedding: &[f32],
        brand: Option<&str>,
    ) -> Result<Vec<RagChunkCandidate>, String> {
        #[cfg(unix)]
        if let Some(socket) = &self.remote {
            return socket
                .call(
                    "search_rag_vectors",
                    json!({"embedding":embedding,"brand":brand}),
                )
                .await;
        }

        if embedding.len() != 1024 {
            return Err(format!(
                "RAG query embedding must contain 1024 values (got {})",
                embedding.len()
            ));
        }
        let sql = if brand.is_some() {
            "SELECT path, text, brand, chunk_index, vector::distance::knn() AS distance FROM rag_chunk WHERE brand = $brand AND embedding <|30,100|> $embedding LIMIT 30;"
        } else {
            "SELECT path, text, brand, chunk_index, vector::distance::knn() AS distance FROM rag_chunk WHERE embedding <|30,100|> $embedding LIMIT 30;"
        };
        let mut response = self
            .db
            .query(sql)
            .bind(("embedding", embedding.to_vec()))
            .bind(("brand", brand.unwrap_or_default().to_owned()))
            .await
            .map_err(|e| format!("SurrealDB vector search failed: {e}"))?;
        response
            .take(0)
            .map_err(|e| format!("Failed to decode SurrealDB vector search results: {e}"))
    }

    /// Retrieve full-text candidates. These supplement vector results so exact
    /// command names remain discoverable, then the RAG reranker evaluates them.
    pub async fn search_rag_lexical(
        &self,
        query: &str,
        brand: Option<&str>,
    ) -> Result<Vec<RagChunkCandidate>, String> {
        #[cfg(unix)]
        if let Some(socket) = &self.remote {
            return socket
                .call("search_rag_lexical", json!({"query":query,"brand":brand}))
                .await;
        }

        let sql = if brand.is_some() {
            "SELECT path, text, brand, chunk_index, 2.0 AS distance FROM rag_chunk WHERE brand = $brand AND text @1@ $query LIMIT 30;"
        } else {
            "SELECT path, text, brand, chunk_index, 2.0 AS distance FROM rag_chunk WHERE text @1@ $query LIMIT 30;"
        };
        let mut response = self
            .db
            .query(sql)
            .bind(("brand", brand.unwrap_or_default().to_owned()))
            .bind(("query", query.to_owned()))
            .await
            .map_err(|e| format!("SurrealDB full-text search failed: {e}"))?;
        response
            .take(0)
            .map_err(|e| format!("Failed to decode SurrealDB full-text search results: {e}"))
    }

    pub async fn rag_document_chunks(&self, path: &str) -> Result<Vec<RagDocumentChunk>, String> {
        #[cfg(unix)]
        if let Some(socket) = &self.remote {
            return socket
                .call("rag_document_chunks", json!({"path":path}))
                .await;
        }

        let mut response = self
            .db
            .query("SELECT path, text, chunk_index, title, summary FROM rag_chunk WHERE path = $path ORDER BY chunk_index ASC;")
            .bind(("path", path.to_owned()))
            .await
            .map_err(|e| format!("Failed to read RAG document {path}: {e}"))?;
        response
            .take(0)
            .map_err(|e| format!("Failed to decode RAG document {path}: {e}"))
    }

    /// Return the stored content hash of a previously ingested document if available.
    pub async fn rag_document_hash(&self, path: &str) -> Result<Option<String>, String> {
        #[cfg(unix)]
        if let Some(socket) = &self.remote {
            let _ = socket;
            return Ok(None);
        }

        let mut response = self
            .db
            .query("SELECT VALUE content_hash FROM rag_chunk WHERE path = $path AND chunk_index = 0 LIMIT 1;")
            .bind(("path", path.to_owned()))
            .await
            .map_err(|e| format!("Failed to check RAG hash for {path}: {e}"))?;
        let values: Vec<Option<String>> = response.take(0).unwrap_or_default();
        Ok(values.into_iter().flatten().find(|s| !s.is_empty()))
    }
}
