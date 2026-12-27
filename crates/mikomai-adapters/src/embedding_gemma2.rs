//! Unified embedding provider facade.
//!
//! By default Mikomai does not pull in ONNX Runtime (`ort`), `tokenizers`, or
//! `hf-hub`. Vector embeddings are provided through GGUF (`MIKOMAI_EMBEDDING_GGUF_PATH`)
//! or the opt-in `onnx-embedding` Cargo feature. When no vector embedder is
//! configured, `PortableRag` transparently uses SQLite FTS5 + CJK hybrid
//! lexical retrieval with strict vendor filtering and clean snippet formatting.

pub const EMBEDDING_DIMENSION: usize = 768;

#[cfg(feature = "onnx-embedding")]
#[path = "embedding_gemma2_onnx.rs"]
mod onnx_impl;

#[cfg(feature = "onnx-embedding")]
pub use onnx_impl::{EmbeddingGemma2, MODEL_ID};

#[cfg(not(feature = "onnx-embedding"))]
pub const MODEL_ID: &str = "none (use SQLite FTS5 or opt-in --features onnx-embedding)";

/// Default embedder handle owned by `MikomaiService`.
/// Returns an explicit error when the optional `onnx-embedding` feature is
/// disabled so callers cleanly fall back to SQLite FTS5 + CJK hybrid search.
#[cfg(not(feature = "onnx-embedding"))]
#[derive(Default)]
pub struct EmbeddingGemma2;

#[cfg(not(feature = "onnx-embedding"))]
impl EmbeddingGemma2 {
    pub fn new() -> Self {
        Self
    }
}

#[cfg(not(feature = "onnx-embedding"))]
impl crate::portable_rag::RagEmbedder for EmbeddingGemma2 {
    fn is_available(&self) -> bool {
        false
    }
    fn embed(&self, inputs: &[String]) -> Result<Vec<Vec<f32>>, String> {
        if inputs.is_empty() {
            return Ok(Vec::new());
        }
        Err("No vector embedder enabled in this build (ONNX Runtime removed from default build); using SQLite FTS5 hybrid search".into())
    }
}
