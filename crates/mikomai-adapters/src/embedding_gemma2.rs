//! Shared EmbeddingGemma 2 constants and default fallback embedder.
//!
//! Actual vector embeddings are provided by `mikomai-llm-llamacpp`'s
//! `EmbeddingGemma2Gguf` (`ggml-org/embeddinggemma-2-GGUF`) and injected through
//! `MikomaiService::with_embedder`. When no embedder is configured or the model
//! cannot be downloaded/loaded, `PortableRag` transparently uses SQLite FTS5 +
//! CJK hybrid lexical retrieval.

pub const MODEL_ID: &str = "ggml-org/embeddinggemma-2-GGUF";
pub const EMBEDDING_DIMENSION: usize = 768;

/// Fallback embedder used when no GGUF embedder is injected.
#[derive(Default)]
pub struct EmbeddingGemma2;

impl EmbeddingGemma2 {
    pub fn new() -> Self {
        Self
    }
}

impl crate::portable_rag::RagEmbedder for EmbeddingGemma2 {
    fn is_available(&self) -> bool {
        false
    }
    fn embed(&self, inputs: &[String]) -> Result<Vec<Vec<f32>>, String> {
        if inputs.is_empty() {
            return Ok(Vec::new());
        }
        Err("no GGUF vector embedder injected; using SQLite FTS5 hybrid search".into())
    }
}
