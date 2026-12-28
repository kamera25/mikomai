//! Common LLM contract. Reuse the domain's existing ports rather than add
//! another generation interface. No backend implementation is selected here.
pub use mikomai_core::error;
use mikomai_core::error::{CoreError, CoreResult};
pub use mikomai_core::port::{
    InferenceCapabilities, InferencePort, ModelAvailability, PortFuture, StreamingInferencePort,
    TokenLimits, VisionPort,
};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

/// Runtime-injectable local GGUF/model backend contract used by `mikomai-app`.
/// Composition roots (`mikomai-bindings`, `mikomai-cli`) supply concrete
/// implementations such as `mikomai-llm-llamacpp::LocalInference`.
pub trait LocalModelBackend:
    InferencePort + StreamingInferencePort + VisionPort + Send + Sync
{
    fn cancellation_flag(&self) -> &AtomicBool;
    fn cancel(&self) {
        self.cancellation_flag().store(true, Ordering::Relaxed);
    }
    fn reset_cancellation(&self) {
        self.cancellation_flag().store(false, Ordering::Relaxed);
    }
    fn load(&self, path: &Path) -> CoreResult<String>;
    fn unload(&self) -> CoreResult<()>;
    fn status(&self) -> CoreResult<String>;
    fn active_backend(&self) -> String;
    fn set_params(
        &self,
        temperature: f32,
        repetition_penalty: f32,
        n_ctx: u32,
        max_new_tokens: u32,
    ) -> CoreResult<String>;
    fn configure_vision(&self, enabled: bool, projector: Option<&Path>) -> CoreResult<String>;
    fn configure_mtp(&self, enabled: bool, draft_model: Option<&Path>) -> CoreResult<String>;
    fn infer(&self, prompt: &str) -> CoreResult<String>;
    fn infer_constrained(&self, prompt: &str, grammar: &str) -> CoreResult<String>;
    fn score_choice_logits(
        &self,
        system: &str,
        prompt: &str,
        option_keys: &[String],
    ) -> CoreResult<Vec<f32>>;
}

/// Safe fallback backend used when a `MikomaiService` is constructed without
/// an injected local inference runtime.
#[derive(Debug, Default)]
pub struct DisabledLocalModelBackend {
    cancelled: AtomicBool,
}

impl DisabledLocalModelBackend {
    pub fn new() -> Self {
        Self::default()
    }
}

impl InferencePort for DisabledLocalModelBackend {
    fn complete<'a>(&'a self, _prompt: &'a str) -> PortFuture<'a, String> {
        Box::pin(async { Err(CoreError::internal("local model backend is not configured")) })
    }
    fn availability(&self) -> ModelAvailability {
        ModelAvailability::Unavailable {
            reason: "local model backend is not configured".to_string(),
        }
    }
    fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }
}

impl StreamingInferencePort for DisabledLocalModelBackend {
    fn complete_streaming(
        &self,
        _prompt: &str,
        _on_chunk: &mut dyn FnMut(&str, bool),
    ) -> CoreResult<String> {
        Err(CoreError::unsupported(
            "local model backend is not configured",
        ))
    }
}

impl VisionPort for DisabledLocalModelBackend {
    fn analyze<'a>(
        &'a self,
        _request: &'a mikomai_core::vision::VisionRequest,
    ) -> PortFuture<'a, String> {
        Box::pin(async {
            Err(CoreError::unsupported(
                "local model backend is not configured",
            ))
        })
    }
}

impl LocalModelBackend for DisabledLocalModelBackend {
    fn cancellation_flag(&self) -> &AtomicBool {
        &self.cancelled
    }
    fn load(&self, _path: &Path) -> CoreResult<String> {
        Err(CoreError::unsupported(
            "local model backend is not configured",
        ))
    }
    fn unload(&self) -> CoreResult<()> {
        Ok(())
    }
    fn status(&self) -> CoreResult<String> {
        Ok(String::new())
    }
    fn active_backend(&self) -> String {
        "none".to_string()
    }
    fn set_params(&self, _: f32, _: f32, _: u32, _: u32) -> CoreResult<String> {
        Ok("no backend configured".to_string())
    }
    fn configure_vision(&self, _: bool, _: Option<&Path>) -> CoreResult<String> {
        Err(CoreError::unsupported(
            "local model backend is not configured",
        ))
    }
    fn configure_mtp(&self, _: bool, _: Option<&Path>) -> CoreResult<String> {
        Err(CoreError::unsupported(
            "local model backend is not configured",
        ))
    }
    fn infer(&self, _prompt: &str) -> CoreResult<String> {
        Err(CoreError::unsupported(
            "local model backend is not configured",
        ))
    }
    fn infer_constrained(&self, _prompt: &str, _grammar: &str) -> CoreResult<String> {
        Err(CoreError::unsupported(
            "local model backend is not configured",
        ))
    }
    fn score_choice_logits(&self, _: &str, _: &str, _: &[String]) -> CoreResult<Vec<f32>> {
        Err(CoreError::unsupported(
            "local model backend is not configured",
        ))
    }
}

/// Runtime-injectable text embedding backend used by vector RAG.
/// Composition roots supply concrete implementations such as
/// `mikomai_llm_llamacpp::EmbeddingGemma2Gguf`.
pub trait TextEmbedder: Send + Sync {
    fn is_available(&self) -> bool;
    fn embed(&self, inputs: &[String]) -> CoreResult<Vec<Vec<f32>>>;
}

/// Safe fallback embedder used when no embedding runtime is injected.
#[derive(Debug, Default)]
pub struct DisabledTextEmbedder;

impl DisabledTextEmbedder {
    pub fn new() -> Self {
        Self
    }
}

impl TextEmbedder for DisabledTextEmbedder {
    fn is_available(&self) -> bool {
        false
    }
    fn embed(&self, inputs: &[String]) -> CoreResult<Vec<Vec<f32>>> {
        if inputs.is_empty() {
            return Ok(Vec::new());
        }
        Err(CoreError::internal(
            "no GGUF embedding backend is configured",
        ))
    }
}
