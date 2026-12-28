use super::{types::*, PortableGraph};
use crate::error::{AdapterError, AdapterResult};
use mikomai_store::rag::StoredRagChunk;
use std::collections::HashMap;

pub(super) fn stable_rag_id(value: &str) -> String {
    let hash = value.bytes().fold(0xcbf29ce484222325_u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3)
    });
    format!("{hash:016x}")
}

impl PortableGraph {
    /// Atomically replace all chunks and FTS5 entries for a document.
    pub async fn replace_rag_document(
        &self,
        path: &str,
        chunks: &[RagChunkRecord],
    ) -> AdapterResult<()> {
        let mut stored = Vec::with_capacity(chunks.len());
        for chunk in chunks {
            if chunk.path != path {
                return Err(AdapterError::internal(format!(
                    "RAG chunk path mismatch while storing {path}"
                )));
            }
            if !chunk.embedding.is_empty()
                && chunk.embedding.len() != crate::embedding_gemma2::EMBEDDING_DIMENSION
            {
                return Err(AdapterError::internal(format!(
                    "RAG embedding for {path} must contain {} values (got {})",
                    crate::embedding_gemma2::EMBEDDING_DIMENSION,
                    chunk.embedding.len()
                )));
            }
            let id = stable_rag_id(&format!("{}:{}", chunk.path, chunk.chunk_index));
            stored.push(StoredRagChunk {
                id,
                path: chunk.path.clone(),
                chunk_index: chunk.chunk_index,
                brand: chunk.brand.clone(),
                title: chunk.title.clone(),
                summary: chunk.summary.clone(),
                os_version: chunk.os_version.clone(),
                category: chunk.category.clone(),
                command_type: chunk.command_type.clone(),
                target_model: chunk.target_model.clone(),
                content_hash: chunk.content_hash.clone(),
                text: chunk.text.clone(),
                embedding: chunk.embedding.clone(),
            });
        }
        self.store
            .replace_rag_document(path, &stored)
            .map_err(Into::into)
    }

    /// Retrieve top-30 nearest vector candidates using cosine distance.
    pub async fn search_rag_vectors(
        &self,
        embedding: &[f32],
        brand: Option<&str>,
    ) -> AdapterResult<Vec<RagChunkCandidate>> {
        if embedding.len() != crate::embedding_gemma2::EMBEDDING_DIMENSION {
            return Err(AdapterError::internal(format!(
                "RAG query embedding must contain {} values (got {})",
                crate::embedding_gemma2::EMBEDDING_DIMENSION,
                embedding.len()
            )));
        }
        Ok(self
            .store
            .search_rag_vectors(embedding, brand, 30)?
            .into_iter()
            .map(|r| RagChunkCandidate {
                path: r.path,
                text: r.text,
                brand: r.brand,
                chunk_index: r.chunk_index,
                distance: r.distance,
            })
            .collect())
    }

    /// Retrieve BM25-ranked full-text candidates from SQLite FTS5.
    pub async fn search_rag_lexical(
        &self,
        query: &str,
        brand: Option<&str>,
    ) -> AdapterResult<Vec<RagChunkCandidate>> {
        Ok(self
            .store
            .search_rag_lexical(query, brand, 30)?
            .into_iter()
            .map(|r| RagChunkCandidate {
                path: r.path,
                text: r.text,
                brand: r.brand,
                chunk_index: r.chunk_index,
                distance: r.distance,
            })
            .collect())
    }

    /// CJK-safe substring search over stored chunks when FTS5 unicode61 misses contiguous terms.
    pub async fn search_rag_substring(
        &self,
        terms: &[String],
        brand: Option<&str>,
        limit: usize,
    ) -> AdapterResult<Vec<RagChunkCandidate>> {
        Ok(self
            .store
            .search_rag_substring(terms, brand, limit)?
            .into_iter()
            .map(|r| RagChunkCandidate {
                path: r.path,
                text: r.text,
                brand: r.brand,
                chunk_index: r.chunk_index,
                distance: r.distance,
            })
            .collect())
    }

    pub async fn rag_document_chunks(&self, path: &str) -> AdapterResult<Vec<RagDocumentChunk>> {
        Ok(self
            .store
            .rag_document_chunks(path)?
            .into_iter()
            .map(|r| RagDocumentChunk {
                path: r.path,
                text: r.text,
                chunk_index: r.chunk_index,
                title: r.title,
                summary: r.summary,
            })
            .collect())
    }

    pub async fn rag_document_hash(&self, path: &str) -> AdapterResult<Option<String>> {
        self.store.rag_document_hash(path).map_err(Into::into)
    }

    pub async fn rag_document_hashes(&self) -> AdapterResult<HashMap<String, String>> {
        self.store.rag_document_hashes().map_err(Into::into)
    }
}
