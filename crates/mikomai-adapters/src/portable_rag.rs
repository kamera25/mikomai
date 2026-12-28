//! Portable vector RAG over the `rag_chunk` table owned by `PortableGraph`.
//!
//! The platform supplies the embedding model; this module owns the legacy
//! chunking, multilingual retrieval, reranking, citation, preview, and bounded
//! document-expansion behavior.

use crate::error::{AdapterError, AdapterResult};
use crate::portable_graph::{PortableGraph, RagChunkCandidate, RagChunkRecord};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

const EMBEDDING_DIMENSION: usize = crate::embedding_gemma2::EMBEDDING_DIMENSION;

/// Host-provided embedding implementation. Inputs are formatted with the
/// EmbeddingGemma 2 task/document prefixes by this module.
pub trait RagEmbedder: Send + Sync {
    fn is_available(&self) -> bool {
        true
    }
    fn embed(&self, inputs: &[String]) -> Result<Vec<Vec<f32>>, String>;
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RagCitation {
    pub source_path: String,
    pub similarity_score: f32,
    pub rank: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RagSearchResult {
    pub success: bool,
    pub output: String,
    pub citations: Vec<RagCitation>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RagDocumentPreview {
    pub path: String,
    pub title: String,
    pub summary: String,
}

#[derive(Debug, Clone)]
struct RankedChunk {
    candidate: RagChunkCandidate,
    score: f32,
}

/// RAG orchestration using the graph's existing SQLite WAL database handle.
pub struct PortableRag {
    graph: PortableGraph,
    embedder: Arc<dyn RagEmbedder>,
}

impl PortableRag {
    pub fn new(graph: PortableGraph, embedder: Arc<dyn RagEmbedder>) -> Self {
        Self { graph, embedder }
    }

    /// Ingest one Markdown file or recursively ingest Markdown files below a
    /// directory. Each source replaces its prior chunks by stable path/index ID.
    pub async fn ingest_path(&self, path: &Path) -> AdapterResult<usize> {
        let mut files = Vec::new();
        collect_markdown_files(path, &mut files)?;
        files.sort();
        if files.is_empty() {
            return Ok(0);
        }
        let existing_hashes = self.graph.rag_document_hashes().await.unwrap_or_default();

        struct PendingDoc {
            source_path: String,
            content_hash: String,
            brand: String,
            title: String,
            summary: String,
            os_version: String,
            category: String,
            command_type: String,
            target_model: String,
            chunks: Vec<String>,
        }

        let mut pending_docs = Vec::new();
        let mut flat_inputs: Vec<(usize, usize, String)> = Vec::new();

        for file in files {
            let raw = fs::read_to_string(&file).map_err(|e| {
                AdapterError::internal(format!("Failed to read {}: {e}", file.display()))
            })?;
            let source_path = file.to_string_lossy().to_string();
            let content_hash = content_sha256(&raw);
            if existing_hashes
                .get(&source_path)
                .is_some_and(|existing| existing == &content_hash)
            {
                continue;
            }
            let (metadata, content) = parse_frontmatter(&raw);
            let document = replace_metadata_placeholders(content, &metadata);
            let title = document_title(&document, &file);
            let summary = summarize_text(&document);
            let chunks = split_chunks(&document, 1400, 180)?;
            let is_openconfig_index = metadata
                .get("doc_type")
                .is_some_and(|v| v.trim().eq_ignore_ascii_case("openconfig_index"));
            let brand = if is_openconfig_index {
                "openconfig".to_owned()
            } else {
                metadata
                    .get("brand")
                    .map(|value| normalize_brand(value).unwrap_or_else(|| value.trim().to_owned()))
                    .unwrap_or_default()
            };
            let doc_idx = pending_docs.len();
            let doc_title = if title.trim().is_empty() {
                "none"
            } else {
                title.trim()
            };
            for (chunk_idx, chunk) in chunks.iter().enumerate() {
                flat_inputs.push((
                    doc_idx,
                    chunk_idx,
                    format!("title: {doc_title} | text: {chunk}"),
                ));
            }
            pending_docs.push(PendingDoc {
                source_path,
                content_hash,
                brand,
                title,
                summary,
                os_version: metadata.get("os_version").cloned().unwrap_or_default(),
                category: metadata.get("category").cloned().unwrap_or_default(),
                command_type: metadata.get("command_type").cloned().unwrap_or_default(),
                target_model: metadata.get("target_model").cloned().unwrap_or_default(),
                chunks,
            });
        }

        if pending_docs.is_empty() {
            return Ok(0);
        }

        let mut doc_embeddings: Vec<Vec<Vec<f32>>> = pending_docs
            .iter()
            .map(|doc| vec![Vec::new(); doc.chunks.len()])
            .collect();

        if !flat_inputs.is_empty() && self.embedder.is_available() {
            // Sort by byte length so similarly-sized chunks share a batch, avoiding
            // padding short OpenConfig index chunks out to 512 tokens.
            flat_inputs.sort_by_key(|(_, _, text)| text.len());
            const EMBED_BATCH_SIZE: usize = 24;
            for batch in flat_inputs.chunks(EMBED_BATCH_SIZE) {
                let batch_texts: Vec<String> =
                    batch.iter().map(|(_, _, text)| text.clone()).collect();
                let batch_vecs = match self.embedder.embed(&batch_texts) {
                    Ok(vecs) => vecs,
                    Err(e) => {
                        eprintln!(
                            "mikomai: embedding unavailable during ingest ({e}); indexing text-only for SQLite FTS5"
                        );
                        break;
                    }
                };
                validate_embedding_batch(&batch_texts, &batch_vecs, "ingest_batch")?;
                for ((doc_idx, chunk_idx, _), vec) in batch.iter().zip(batch_vecs) {
                    doc_embeddings[*doc_idx][*chunk_idx] = vec;
                }
            }
        }

        let mut count = 0;
        for (doc, embeddings) in pending_docs.into_iter().zip(doc_embeddings) {
            let records: Vec<_> = doc
                .chunks
                .into_iter()
                .zip(embeddings)
                .enumerate()
                .map(|(chunk_index, (text, embedding))| RagChunkRecord {
                    path: doc.source_path.clone(),
                    text,
                    brand: doc.brand.clone(),
                    title: doc.title.clone(),
                    summary: doc.summary.clone(),
                    os_version: doc.os_version.clone(),
                    category: doc.category.clone(),
                    command_type: doc.command_type.clone(),
                    target_model: doc.target_model.clone(),
                    chunk_index,
                    content_hash: doc.content_hash.clone(),
                    embedding,
                })
                .collect();
            self.graph
                .replace_rag_document(&doc.source_path, &records)
                .await?;
            count += records.len();
        }
        Ok(count)
    }

    /// Search vector-nearest chunks, supplement with exact full-text matches,
    /// then apply the previous semantic/lexical evidence thresholds and
    /// citation format. `query` should already have vendor-context tags
    /// removed and any registered-device vendor resolved by the host.
    pub async fn search(
        &self,
        query: &str,
        brand_filter: Option<&str>,
    ) -> AdapterResult<RagSearchResult> {
        if query.trim().is_empty() {
            return Err(AdapterError::internal("NW-DB search query is required"));
        }
        let brand = match brand_filter.filter(|value| !value.trim().is_empty()) {
            Some(value) => Some(normalize_brand(value).ok_or_else(|| {
                AdapterError::invalid_input(
                    "Raw RAG filters are no longer supported; use a vendor context",
                )
            })?),
            None => None,
        };

        let instruction_query = format!("task: search result | query: {query}");
        let inputs = vec![instruction_query];
        let mut embeddings = self
            .embedder
            .embed(&inputs)
            .map_err(AdapterError::internal)?;
        validate_embedding_batch(&inputs, &embeddings, "query")?;
        let embedding = embeddings.pop().expect("batch length validated");
        let terms = lexical_terms(query).join(" ");

        let (vec_res, idx_vec_res, lex_res, idx_lex_res) = tokio::join!(
            self.graph.search_rag_vectors(&embedding, brand.as_deref()),
            async {
                if brand.is_some() {
                    self.graph
                        .search_rag_vectors(&embedding, Some("openconfig"))
                        .await
                        .unwrap_or_default()
                } else {
                    Vec::new()
                }
            },
            async {
                if !terms.is_empty() {
                    self.graph
                        .search_rag_lexical(&terms, brand.as_deref())
                        .await
                } else {
                    Ok(Vec::new())
                }
            },
            async {
                if brand.is_some() && !terms.is_empty() {
                    self.graph
                        .search_rag_lexical(&terms, Some("openconfig"))
                        .await
                        .unwrap_or_default()
                } else {
                    Vec::new()
                }
            }
        );

        let mut candidates = vec_res?;
        let mut ranked_lists: Vec<Vec<RagChunkCandidate>> = Vec::new();
        ranked_lists.push(candidates.clone());
        if !idx_vec_res.is_empty() {
            ranked_lists.push(idx_vec_res.clone());
        }
        let lex_vec = lex_res?;
        if !lex_vec.is_empty() {
            ranked_lists.push(lex_vec.clone());
        }
        if !idx_lex_res.is_empty() {
            ranked_lists.push(idx_lex_res.clone());
        }
        let mut seen: HashSet<_> = candidates
            .iter()
            .map(|candidate| (candidate.path.clone(), candidate.chunk_index))
            .collect();
        for extra in idx_vec_res.into_iter().chain(lex_vec).chain(idx_lex_res) {
            if seen.insert((extra.path.clone(), extra.chunk_index)) {
                candidates.push(extra);
            }
        }
        let candidates = fuse_rrf(&ranked_lists, 60.0);
        Ok(format_search_results(candidates, query))
    }

    /// Hybrid lexical search using SQLite FTS5 BM25 + CJK substring fallback.
    /// Works with zero embedding model and strips internal prompt/frontmatter noise.
    pub async fn search_hybrid_lexical(
        &self,
        query: &str,
        brand_filter: Option<&str>,
    ) -> AdapterResult<RagSearchResult> {
        if query.trim().is_empty() {
            return Err(AdapterError::internal("NW-DB search query is required"));
        }
        let brand = brand_filter
            .filter(|value| !value.trim().is_empty())
            .and_then(normalize_brand);
        let terms = lexical_terms(query);
        let fts_hits = self
            .graph
            .search_rag_lexical(query, brand.as_deref())
            .await
            .unwrap_or_default();
        let sub_hits = self
            .graph
            .search_rag_substring(&terms, brand.as_deref(), 20)
            .await
            .unwrap_or_default();
        let fused = fuse_rrf(&[fts_hits, sub_hits], 60.0);
        Ok(format_search_results(fused, query))
    }

    /// Resolve only cited titles and summaries before an LLM chooses sources.
    pub async fn previews_for_search_result(
        &self,
        result: &RagSearchResult,
    ) -> AdapterResult<Vec<RagDocumentPreview>> {
        let mut previews = Vec::new();
        let mut seen = HashSet::new();
        for citation in result.citations.iter().take(5) {
            if !seen.insert(citation.source_path.clone()) {
                continue;
            }
            let chunks = self
                .graph
                .rag_document_chunks(&citation.source_path)
                .await?;
            if let Some(row) = chunks.into_iter().next() {
                previews.push(RagDocumentPreview {
                    path: row.path.clone(),
                    title: if row.title.is_empty() {
                        row.path
                    } else {
                        row.title
                    },
                    summary: if row.summary.is_empty() {
                        summarize_text(&row.text)
                    } else {
                        row.summary
                    },
                });
            }
        }
        Ok(previews)
    }

    /// Expand at most three selected sources and cap the total context at
    /// 18,000 Unicode characters, matching the prior manual-selection flow.
    /// Automatically follows `[TreeLink: brand=... path=...]` links on
    /// OpenConfig index nodes to pull matching vendor IR documents.
    pub async fn expand_selected_documents(&self, paths: &[String]) -> AdapterResult<String> {
        self.expand_selected_documents_for_brand(paths, None).await
    }

    /// Two-stage OpenConfig tree expansion: when a selected path is an
    /// `openconfig_index`, deterministically follow its `[TreeLink: ...]`
    /// entries filtered by `brand_filter` (falling back to all linked vendors
    /// if no vendor-specific link matches).
    pub async fn expand_selected_documents_for_brand(
        &self,
        paths: &[String],
        brand_filter: Option<&str>,
    ) -> AdapterResult<String> {
        const MAX_DOCUMENTS: usize = 3;
        const MAX_CONTEXT_CHARS: usize = 18_000;
        let normalized_brand = brand_filter
            .filter(|v| !v.trim().is_empty())
            .and_then(normalize_brand);
        let mut expanded = String::new();
        let mut visited: HashSet<String> = HashSet::new();
        let mut docs_added = 0usize;

        for path in paths {
            if docs_added >= MAX_DOCUMENTS || expanded.chars().count() >= MAX_CONTEXT_CHARS {
                break;
            }
            if !visited.insert(path.clone()) {
                continue;
            }
            let rows = self.graph.rag_document_chunks(path).await?;
            if rows.is_empty() {
                continue;
            }
            let full_index_text = rows
                .iter()
                .map(|r| r.text.as_str())
                .collect::<Vec<_>>()
                .join("\n");
            let tree_links = extract_tree_links(&full_index_text);
            let is_openconfig_index = full_index_text.contains("DocType: openconfig_index");

            if is_openconfig_index && !tree_links.is_empty() {
                // Keep a compact index header for LLM orientation.
                expanded.push_str(&format!(
                    "\n\n=== OpenConfig索引: {} ({}) ===\n",
                    rows[0].title, path
                ));
                let filtered: Vec<_> = match &normalized_brand {
                    Some(target) => {
                        let matched: Vec<_> = tree_links
                            .iter()
                            .filter(|(b, _)| normalize_brand(b).as_deref() == Some(target.as_str()))
                            .cloned()
                            .collect();
                        if matched.is_empty() {
                            tree_links
                        } else {
                            matched
                        }
                    }
                    None => tree_links,
                };
                let index_parent = Path::new(path).parent().unwrap_or_else(|| Path::new("."));
                let mut child_added = false;
                for (link_brand, rel_link) in filtered.into_iter().take(MAX_DOCUMENTS) {
                    if docs_added >= MAX_DOCUMENTS || expanded.chars().count() >= MAX_CONTEXT_CHARS
                    {
                        break;
                    }
                    // Skip traversing root -> 51 domain indexes indiscriminately.
                    if link_brand == "generic" && rel_link.ends_with("/INDEX.md") {
                        continue;
                    }
                    let resolved = index_parent
                        .join(rel_link.trim_start_matches("./"))
                        .to_string_lossy()
                        .to_string();
                    if !visited.insert(resolved.clone()) {
                        continue;
                    }
                    let child_rows = self.graph.rag_document_chunks(&resolved).await?;
                    if child_rows.is_empty() {
                        continue;
                    }
                    expanded.push_str(&format!(
                        "\n\n=== 選択資料: {} ({}) ===\n",
                        child_rows[0].title, resolved
                    ));
                    for row in child_rows {
                        if expanded.chars().count() >= MAX_CONTEXT_CHARS {
                            break;
                        }
                        expanded.push_str(&crate::knowledge::sanitize_for_display(&row.text));
                        expanded.push('\n');
                    }
                    docs_added += 1;
                    child_added = true;
                }
                if !child_added {
                    for row in rows {
                        if expanded.chars().count() >= MAX_CONTEXT_CHARS {
                            break;
                        }
                        expanded.push_str(&crate::knowledge::sanitize_for_display(&row.text));
                        expanded.push('\n');
                    }
                    docs_added += 1;
                }
                continue;
            }

            expanded.push_str(&format!(
                "\n\n=== 選択資料: {} ({}) ===\n",
                rows[0].title, path
            ));
            for row in rows {
                if expanded.chars().count() >= MAX_CONTEXT_CHARS {
                    break;
                }
                expanded.push_str(&crate::knowledge::sanitize_for_display(&row.text));
                expanded.push('\n');
            }
            docs_added += 1;
        }
        if expanded.chars().count() > MAX_CONTEXT_CHARS {
            expanded = expanded.chars().take(MAX_CONTEXT_CHARS).collect();
        }
        Ok(expanded)
    }
}

fn validate_embedding_batch(
    inputs: &[String],
    outputs: &[Vec<f32>],
    label: &str,
) -> AdapterResult<()> {
    if inputs.len() != outputs.len() {
        return Err(AdapterError::internal(format!(
            "Embedding {label} returned {} vectors for {} inputs",
            outputs.len(),
            inputs.len()
        )));
    }
    if let Some((index, vector)) = outputs
        .iter()
        .enumerate()
        .find(|(_, vector)| vector.len() != EMBEDDING_DIMENSION)
    {
        return Err(AdapterError::internal(format!(
            "Embedding {label} vector {index} must contain {EMBEDDING_DIMENSION} values (got {})",
            vector.len()
        )));
    }
    Ok(())
}

fn format_search_results(candidates: Vec<RagChunkCandidate>, query: &str) -> RagSearchResult {
    let mut ranked: Vec<_> = candidates
        .into_iter()
        .filter_map(|candidate| {
            evidence_score(&candidate, query).map(|score| RankedChunk { candidate, score })
        })
        .collect();
    ranked.sort_by(|left, right| right.score.total_cmp(&left.score));

    if query.to_lowercase().contains("hostname") {
        let hostname: Vec<_> = ranked
            .iter()
            .filter(|item| item.candidate.text.to_lowercase().contains("hostname"))
            .cloned()
            .collect();
        if !hostname.is_empty() {
            ranked = hostname;
        }
    }

    let mut output = String::new();
    let mut citations = Vec::new();
    let mut chunks_per_path: HashMap<String, usize> = HashMap::new();
    for item in ranked {
        let count = chunks_per_path
            .entry(item.candidate.path.clone())
            .or_default();
        if *count >= 2 {
            continue;
        }
        *count += 1;
        let citation = RagCitation {
            source_path: item.candidate.path,
            similarity_score: item.score,
            rank: citations.len() + 1,
        };
        output.push_str(&format_citation(&citation, &item.candidate.text));
        citations.push(citation);
        if citations.len() == 5 {
            break;
        }
    }

    if output.is_empty() {
        output = "RAG データベースに該当する情報が見つかりませんでした。".to_owned();
    }
    RagSearchResult {
        success: true,
        output,
        citations,
    }
}

fn evidence_score(candidate: &RagChunkCandidate, query: &str) -> Option<f32> {
    let lexical = lexical_overlap(query, &candidate.text);
    let semantic = (1.0 - candidate.distance / 2.0).clamp(0.0, 1.0);
    let score = 0.60 * semantic + 0.40 * lexical;
    ((candidate.distance <= 0.85 || lexical >= 0.5) && score >= 0.32).then_some(score)
}

fn fuse_rrf(lists: &[Vec<RagChunkCandidate>], k: f32) -> Vec<RagChunkCandidate> {
    let mut scores: HashMap<(String, usize), (f32, RagChunkCandidate)> = HashMap::new();
    for list in lists {
        for (rank, candidate) in list.iter().enumerate() {
            let key = (candidate.path.clone(), candidate.chunk_index);
            let boost = 1.0 / (k + (rank as f32) + 1.0);
            scores
                .entry(key)
                .and_modify(|(total, existing)| {
                    *total += boost;
                    if candidate.distance < existing.distance {
                        existing.distance = candidate.distance;
                    }
                })
                .or_insert_with(|| (boost, candidate.clone()));
        }
    }
    let mut fused: Vec<(f32, RagChunkCandidate)> = scores.into_values().collect();
    fused.sort_by(|a, b| {
        b.0.total_cmp(&a.0)
            .then_with(|| a.1.distance.total_cmp(&b.1.distance))
    });
    fused.into_iter().map(|(_, c)| c).collect()
}

fn format_citation(citation: &RagCitation, text: &str) -> String {
    let clean = crate::knowledge::sanitize_for_display(text);
    format!(
        "\n--- 根拠 [{}] (ソース: {}, 類似度スコア: {:.2}) ---\n{}\n",
        citation.rank, citation.source_path, citation.similarity_score, clean
    )
}

fn is_japanese(c: char) -> bool {
    ('\u{3040}'..='\u{30ff}').contains(&c) || ('\u{4e00}'..='\u{9fff}').contains(&c)
}

fn lexical_terms(query: &str) -> Vec<String> {
    let mut terms = Vec::new();
    let mut token = String::new();
    let mut japanese_token = false;
    let flush = |token: &mut String, japanese: bool, terms: &mut Vec<String>| {
        if token.chars().count() >= 2 {
            let normalized = token.to_lowercase();
            terms.push(normalized.clone());
            if japanese {
                let chars: Vec<_> = normalized.chars().collect();
                for pair in chars.windows(2) {
                    terms.push(pair.iter().collect());
                }
            }
        }
        token.clear();
    };
    for c in query.chars() {
        let japanese = is_japanese(c);
        let term_char = c.is_alphanumeric() || c == '-' || c == '_' || japanese;
        if !term_char {
            flush(&mut token, japanese_token, &mut terms);
            japanese_token = false;
        } else {
            if !token.is_empty() && japanese != japanese_token {
                flush(&mut token, japanese_token, &mut terms);
            }
            token.push(c);
            japanese_token = japanese;
        }
    }
    flush(&mut token, japanese_token, &mut terms);
    terms.sort();
    terms.dedup();
    terms
}

fn lexical_overlap(query: &str, text: &str) -> f32 {
    let terms = lexical_terms(query);
    if terms.is_empty() {
        return 0.0;
    }
    let text = text.to_lowercase();
    terms
        .iter()
        .filter(|term| text.contains(term.as_str()))
        .count() as f32
        / terms.len() as f32
}

fn extract_tree_links(text: &str) -> Vec<(String, String)> {
    let mut links = Vec::new();
    for line in text.lines() {
        let Some(rest) = line.trim().strip_prefix("[TreeLink:") else {
            continue;
        };
        let Some(inner) = rest.strip_suffix(']') else {
            continue;
        };
        let mut brand = None;
        let mut path = None;
        for part in inner.split_whitespace() {
            if let Some(v) = part.strip_prefix("brand=") {
                brand = Some(v.to_owned());
            } else if let Some(v) = part.strip_prefix("path=") {
                path = Some(v.to_owned());
            }
        }
        if let (Some(b), Some(p)) = (brand, path) {
            links.push((b, p));
        }
    }
    links
}

fn collect_markdown_files(path: &Path, files: &mut Vec<PathBuf>) -> AdapterResult<()> {
    if path.is_file() {
        if path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("md"))
        {
            files.push(path.to_path_buf());
        }
        return Ok(());
    }
    for entry in fs::read_dir(path)
        .map_err(|e| AdapterError::internal(format!("Failed to read {}: {e}", path.display())))?
    {
        collect_markdown_files(
            &entry
                .map_err(|e| AdapterError::internal(e.to_string()))?
                .path(),
            files,
        )?;
    }
    Ok(())
}

fn parse_frontmatter(raw: &str) -> (HashMap<String, String>, &str) {
    let Some(rest) = raw.strip_prefix("---\n") else {
        return (HashMap::new(), raw);
    };
    let Some(end) = rest.find("\n---\n") else {
        return (HashMap::new(), raw);
    };
    let metadata = rest[..end]
        .lines()
        .filter_map(|line| line.split_once(':'))
        .map(|(key, value)| (key.trim().to_owned(), value.trim().to_owned()))
        .collect();
    (metadata, &rest[end + 5..])
}

fn replace_metadata_placeholders(content: &str, metadata: &HashMap<String, String>) -> String {
    metadata
        .iter()
        .fold(content.to_owned(), |result, (key, value)| {
            result.replace(&format!("{{{key}}}"), value)
        })
}

fn document_title(document: &str, path: &Path) -> String {
    document
        .lines()
        .find_map(|line| line.trim().strip_prefix('#').map(str::trim))
        .filter(|title| !title.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| {
            path.file_stem()
                .and_then(|name| name.to_str())
                .unwrap_or("Untitled")
                .to_owned()
        })
}

fn summarize_text(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(240)
        .collect()
}

fn content_sha256(raw: &str) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(raw.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn split_chunks(content: &str, chunk_size: usize, overlap: usize) -> AdapterResult<Vec<String>> {
    if chunk_size == 0 || overlap >= chunk_size {
        return Err(AdapterError::internal(
            "Invalid RAG chunk size configuration",
        ));
    }
    // Keep concise documents (including OpenConfig index nodes and compressed IR docs)
    // as a single chunk so TreeLink markers, OpenConfig paths, parameters, and constraints
    // remain colocated in one embedding vector.
    let trimmed = content.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    if trimmed.len() <= chunk_size {
        return Ok(vec![trimmed.to_owned()]);
    }
    let mut chunks = Vec::new();
    for section in content
        .split("\n#")
        .filter(|section| !section.trim().is_empty())
    {
        let section = if content.starts_with(section) {
            section.to_owned()
        } else {
            format!("#{section}")
        };
        if section.len() <= chunk_size {
            chunks.push(section.trim().to_owned());
            continue;
        }
        let mut start = 0;
        while start < section.len() {
            let mut end = (start + chunk_size).min(section.len());
            while end > start && !section.is_char_boundary(end) {
                end -= 1;
            }
            if end < section.len() {
                if let Some(boundary) = section[start..end]
                    .rfind('\n')
                    .filter(|boundary| *boundary > chunk_size / 2)
                {
                    end = start + boundary + 1;
                }
            }
            chunks.push(section[start..end].trim().to_owned());
            if end == section.len() {
                break;
            }
            start = end.saturating_sub(overlap);
        }
    }
    Ok(chunks)
}

fn normalize_brand(input: &str) -> Option<String> {
    if let Some(brand) = mikomai_vendors::normalize_brand(input) {
        if brand != "generic" && brand != "openconfig" {
            return Some(brand.to_owned());
        }
    }
    let normalized = input.trim().to_lowercase().replace([' ', '-', '/'], "_");
    let brand = match normalized.as_str() {
        "fortinet" | "fortigate" | "fortios" => "fortinet",
        "a10" | "a10_ax" | "a10_vthreads" => "a10",
        "paloalto" | "palo_alto" | "panos" | "paloalto_panos" => "paloalto_panos",
        _ => return None,
    };
    Some(brand.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct TestEmbedder;

    impl RagEmbedder for TestEmbedder {
        fn embed(&self, inputs: &[String]) -> Result<Vec<Vec<f32>>, String> {
            Ok(inputs
                .iter()
                .map(|input| {
                    let mut vector = vec![0.0; EMBEDDING_DIMENSION];
                    vector[if input.to_lowercase().contains("cisco") {
                        0
                    } else {
                        1
                    }] = 1.0;
                    vector
                })
                .collect())
        }
    }

    #[test]
    fn reranking_filters_weak_evidence_and_cites_ranked_sources() {
        let exact = RagChunkCandidate {
            path: "manual.md".into(),
            text: "Cisco show ip route で経路を確認します".into(),
            brand: "cisco_ios".into(),
            chunk_index: 0,
            distance: 0.2,
        };
        let unrelated = RagChunkCandidate {
            path: "other.md".into(),
            text: "VLAN の基本用語".into(),
            brand: "cisco_ios".into(),
            chunk_index: 0,
            distance: 1.1,
        };
        let result = format_search_results(vec![unrelated, exact], "Cisco show ip route 経路");
        assert_eq!(result.citations.len(), 1);
        assert_eq!(result.citations[0].source_path, "manual.md");
        assert_eq!(result.citations[0].rank, 1);
        assert!(result.output.contains("根拠 [1]"));
        assert!(result.output.contains("類似度スコア:"));
    }

    #[test]
    fn fuse_rrf_prioritizes_candidates_appearing_in_multiple_rankings() {
        let mk = |path: &str, idx: usize, dist: f32| RagChunkCandidate {
            path: path.into(),
            text: path.into(),
            brand: "furukawa_fitelnet".into(),
            chunk_index: idx,
            distance: dist,
        };
        let vec_list = vec![mk("a.md", 0, 0.1), mk("b.md", 0, 0.2)];
        let fts_list = vec![mk("b.md", 0, 0.4), mk("c.md", 0, 0.5)];
        let fused = fuse_rrf(&[vec_list, fts_list], 60.0);
        assert_eq!(fused[0].path, "b.md");
    }

    #[test]
    fn hostname_query_prefers_hostname_chunks_and_caps_chunks_per_source() {
        let make = |path: &str, index: usize, text: &str| RagChunkCandidate {
            path: path.into(),
            text: text.into(),
            brand: String::new(),
            chunk_index: index,
            distance: 0.2,
        };
        let result = format_search_results(
            vec![
                make("vlan.md", 0, "hostname settings are not here"),
                make("vlan.md", 1, "hostname configuration commands"),
                make("vlan.md", 2, "hostname configuration warning"),
                make("other.md", 0, "hostname command syntax"),
            ],
            "hostname",
        );
        assert_eq!(result.citations.len(), 3);
        assert_eq!(
            result
                .citations
                .iter()
                .filter(|citation| citation.source_path == "vlan.md")
                .count(),
            2
        );
        assert!(result
            .citations
            .iter()
            .any(|citation| citation.source_path == "other.md"));
        assert!(result.output.contains("hostname"));
    }

    #[tokio::test]
    async fn graph_vector_search_applies_brand_filter_and_returns_citations() {
        let db_path = std::env::temp_dir().join(format!("mikomai-rag-{}", uuid::Uuid::new_v4()));
        let graph = PortableGraph::initialize_at(&db_path).await.unwrap();
        let rag = PortableRag::new(graph.clone(), Arc::new(TestEmbedder));
        let docs = db_path.join("docs");
        fs::create_dir_all(&docs).unwrap();
        let cisco = docs.join("cisco.md");
        fs::write(&cisco, "---\nbrand: Cisco\ncategory: routing\n---\n# Cisco routes\nCisco show ip route command displays the routing table.").unwrap();
        let juniper = docs.join("juniper.md");
        fs::write(&juniper, "---\nbrand: Juniper\n---\n# Juniper routes\nJuniper show route command displays the route table.").unwrap();

        assert_eq!(rag.ingest_path(&docs).await.unwrap(), 2);
        let result = rag
            .search("Cisco show ip route", Some("cisco"))
            .await
            .unwrap();
        assert_eq!(result.citations.len(), 1);
        assert!(result.citations[0].source_path.ends_with("cisco.md"));
        let previews = rag.previews_for_search_result(&result).await.unwrap();
        assert_eq!(previews[0].title, "Cisco routes");
        assert!(rag
            .expand_selected_documents(&[cisco.to_string_lossy().into_owned()])
            .await
            .unwrap()
            .contains("show ip route"));

        fs::write(
            &cisco,
            "---\nbrand: Cisco\n---\n# Updated manual\nCisco updated only.",
        )
        .unwrap();
        assert_eq!(rag.ingest_path(&cisco).await.unwrap(), 1);
        let refreshed = graph
            .rag_document_chunks(&cisco.to_string_lossy())
            .await
            .unwrap();
        assert_eq!(refreshed.len(), 1);
        assert_eq!(refreshed[0].title, "Updated manual");
        let _ = fs::remove_dir_all(db_path);
    }

    #[test]
    fn embedding_shape_and_brand_alias_contracts_are_checked() {
        assert_eq!(
            normalize_brand("Furukawa Fitelnet").as_deref(),
            Some("furukawa_fitelnet")
        );
        assert!(validate_embedding_batch(&["x".into()], &[vec![0.0; 3]], "test").is_err());
        assert!(validate_embedding_batch(&["x".into()], &[], "test").is_err());
    }

    #[tokio::test]
    async fn openconfig_index_expands_matching_vendor_ir_child() {
        let db_path =
            std::env::temp_dir().join(format!("mikomai-rag-tree-{}", uuid::Uuid::new_v4()));
        let graph = PortableGraph::initialize_at(&db_path).await.unwrap();
        let rag = PortableRag::new(graph, Arc::new(TestEmbedder));
        let vlan_dir = db_path.join("openconfig/vlan");
        let vendor_dir = vlan_dir.join("vendor");
        fs::create_dir_all(&vendor_dir).unwrap();
        let index_path = vlan_dir.join("INDEX.md");
        fs::write(
            &index_path,
            "---\nschema: mikomai-ir-v1\ndoc_type: openconfig_index\ndomain: vlan\n---\n\n[Schema: mikomai-ir-v1 | DocType: openconfig_index | Brand: vendor_neutral | Domain: vlan | Mode: repo]\n[OpenConfig: /network-instances/network-instance/vlans/vlan]\n[TreeLink: brand=cisco_ios path=vendor/cisco_ios.md]\n[TreeLink: brand=yamaha path=vendor/yamaha.md]\n\n# OpenConfig Index: VLAN\nVLAN switching access trunk\n",
        )
        .unwrap();
        fs::write(
            vendor_dir.join("cisco_ios.md"),
            "---\nschema: mikomai-ir-v1\ndoc_type: vendor_ir\nbrand: cisco_ios\ndomain: vlan\n---\n\n[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: cisco_ios | Domain: vlan | Mode: repo]\n# Cisco VLAN IR\nswitchport mode access\n",
        )
        .unwrap();
        fs::write(
            vendor_dir.join("yamaha.md"),
            "---\nschema: mikomai-ir-v1\ndoc_type: vendor_ir\nbrand: yamaha\ndomain: vlan\n---\n\n[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: yamaha | Domain: vlan | Mode: repo]\n# Yamaha VLAN IR\nvlan lan1/1 802.1q vid=10\n",
        )
        .unwrap();

        assert!(rag.ingest_path(&vlan_dir).await.unwrap() >= 3);
        let expanded_cisco = rag
            .expand_selected_documents_for_brand(
                &[index_path.to_string_lossy().into_owned()],
                Some("cisco_ios"),
            )
            .await
            .unwrap();
        assert!(expanded_cisco.contains("switchport mode access"));
        assert!(!expanded_cisco.contains("802.1q vid=10"));

        let expanded_yamaha = rag
            .expand_selected_documents_for_brand(
                &[index_path.to_string_lossy().into_owned()],
                Some("yamaha"),
            )
            .await
            .unwrap();
        assert!(expanded_yamaha.contains("802.1q vid=10"));
        assert!(!expanded_yamaha.contains("switchport mode access"));

        let _ = fs::remove_dir_all(db_path);
    }
}
