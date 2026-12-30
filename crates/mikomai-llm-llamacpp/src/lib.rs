//! Local text and multimodal inference. Model lifetime is infrastructure,
//! independent of the FFI transport and the Core's response policy.
use mikomai_core::error::{CoreError, CoreResult};
mod context;
pub mod embedding;
pub use embedding::EmbeddingGemma2Gguf;
mod inference;
pub mod logging;
mod mtp;
mod policy;
mod ports;
mod runtime;
#[cfg(test)]
mod tests;

#[cfg(test)]
use context::reusable_prefix;
pub(crate) use inference::{infer_loaded, score_choice_loaded, CachedMtmd, InferOptions};
pub(crate) use policy::{compiled_gpu_backend_label, gpu_layers, resolve_mtp_draft_path};
#[cfg(test)]
use policy::{flash_attn_policy, FlashAttnPolicy};
#[cfg(test)]
use ports::format_vision_chat;

use llama_cpp_2::llama_backend::LlamaBackend;
use llama_cpp_2::model::LlamaModel;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

pub(crate) struct LoadedModel {
    pub(crate) backend: Arc<LlamaBackend>,
    pub(crate) model: Arc<LlamaModel>,
    pub(crate) path: PathBuf,
    pub(crate) gpu_layers: u32,
}

pub(crate) struct LoadedMtpModel {
    pub(crate) model: Arc<LlamaModel>,
    pub(crate) path: PathBuf,
}

pub(crate) struct InferenceConfig {
    pub(crate) temperature: f32,
    pub(crate) repetition_penalty: f32,
    pub(crate) n_ctx: u32,
    pub(crate) max_new_tokens: u32,
}
impl Default for InferenceConfig {
    fn default() -> Self {
        Self {
            temperature: 0.2,
            repetition_penalty: 1.1,
            n_ctx: 8192,
            max_new_tokens: 2048,
        }
    }
}
pub(crate) struct InferenceState {
    pub(crate) model_path: Mutex<Option<PathBuf>>,
    pub(crate) active_backend: Mutex<Option<String>>,
    pub(crate) config: Mutex<InferenceConfig>,
    pub(crate) last_stats: Mutex<InferenceStats>,
    pub(crate) vision: Mutex<Option<PathBuf>>,
    pub(crate) mtp_enabled: AtomicBool,
    pub(crate) mtp_model_path: Mutex<Option<PathBuf>>,
    pub(crate) cancelled: AtomicBool,
}
impl Default for InferenceState {
    fn default() -> Self {
        Self {
            model_path: Mutex::new(None),
            active_backend: Mutex::new(None),
            config: Mutex::new(InferenceConfig::default()),
            last_stats: Mutex::new(InferenceStats::default()),
            vision: Mutex::new(None),
            mtp_enabled: AtomicBool::new(true),
            mtp_model_path: Mutex::new(None),
            cancelled: AtomicBool::new(false),
        }
    }
}
/// A model, configuration, cancellation signal and native worker owned by one service.
#[derive(Clone, Default)]
pub struct LocalInference {
    pub(crate) state: Arc<InferenceState>,
    pub(crate) worker: Arc<OnceLock<CoreResult<Arc<runtime::Worker>>>>,
}
impl LocalInference {
    pub(crate) fn worker(&self) -> CoreResult<&Arc<runtime::Worker>> {
        self.worker
            .get_or_init(|| runtime::Worker::new(self.state.clone()))
            .as_ref()
            .map_err(Clone::clone)
    }
    pub fn cancellation_flag(&self) -> &AtomicBool {
        &self.state.cancelled
    }
    pub fn cancel(&self) {
        self.state.cancelled.store(true, Ordering::Relaxed);
    }
    pub fn reset_cancellation(&self) {
        self.state.cancelled.store(false, Ordering::Relaxed);
    }
    pub fn load(&self, path: &Path) -> CoreResult<String> {
        if !path.is_file() {
            return Err(CoreError::internal(format!(
                "model file does not exist: {}",
                path.display()
            )));
        }
        if path.extension().and_then(|v| v.to_str()) != Some("gguf") {
            return Err(CoreError::internal("model must be a .gguf file"));
        }
        self.worker()?.load(path)
    }
    pub fn active_backend(&self) -> String {
        self.state
            .active_backend
            .lock()
            .ok()
            .and_then(|v| v.clone())
            .unwrap_or_else(|| {
                if self.status().ok().filter(|s| !s.is_empty()).is_some() {
                    "cpu".to_string()
                } else {
                    compiled_gpu_backend_label().to_string()
                }
            })
    }
    pub fn unload(&self) -> CoreResult<()> {
        self.cancel();
        if let Some(worker) = self.worker.get() {
            worker.as_ref().map_err(Clone::clone)?.unload()?;
        }
        Ok(())
    }
}

impl LocalInference {
    pub fn status(&self) -> CoreResult<String> {
        let path = self
            .state
            .model_path
            .lock()
            .map_err(|_| CoreError::internal("model state is unavailable"))?;
        Ok(path
            .as_ref()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default())
    }
    pub fn set_params(
        &self,
        temperature: f32,
        repetition_penalty: f32,
        n_ctx: u32,
        max_new_tokens: u32,
    ) -> CoreResult<String> {
        let mut config = self
            .state
            .config
            .lock()
            .map_err(|_| CoreError::internal("inference config state unavailable"))?;
        if (0.0..=2.0).contains(&temperature) {
            config.temperature = temperature;
        }
        if (0.5..=2.0).contains(&repetition_penalty) {
            config.repetition_penalty = repetition_penalty;
        }
        if (512..=32768).contains(&n_ctx) {
            config.n_ctx = n_ctx;
        }
        if (1..=8192).contains(&max_new_tokens) {
            config.max_new_tokens = max_new_tokens;
        }
        Ok("推論パラメータを更新しました".into())
    }
    pub fn infer(&self, prompt: &str) -> CoreResult<String> {
        self.infer_inner(prompt, None, None, false, |_, _| {})
    }

    pub fn infer_streaming<F: FnMut(&str, bool)>(
        &self,
        prompt: &str,
        on_token: F,
    ) -> CoreResult<String> {
        self.infer_inner(prompt, None, None, true, on_token)
    }
    /// Enforce the grammar at token sampling, independently of prompt compliance.
    pub fn infer_constrained(&self, prompt: &str, grammar: &str) -> CoreResult<String> {
        self.infer_inner(prompt, None, Some(grammar), false, |_, _| {})
    }

    /// Evaluate a single prefill pass and return raw last-token logits for each
    /// discrete single-token option key (used by Nev-style classification).
    pub fn score_choice_logits(
        &self,
        system: &str,
        prompt: &str,
        option_keys: &[String],
    ) -> CoreResult<Vec<f32>> {
        self.worker()?
            .score_choice_logits(system, prompt, option_keys)
    }

    fn infer_inner<F: FnMut(&str, bool)>(
        &self,
        prompt: &str,
        vision: Option<&mikomai_core::vision::VisionRequest>,
        grammar: Option<&str>,
        streaming: bool,
        on_token: F,
    ) -> CoreResult<String> {
        self.worker()?
            .infer(prompt, vision, grammar, streaming, on_token)
    }
}

#[derive(Debug, Clone, Default)]
pub struct InferenceStats {
    pub context_reused: bool,
    pub prompt_tokens: usize,
    pub reused_tokens: usize,
    pub evaluated_tokens: usize,
    pub first_token_ms: f64,
    pub total_ms: f64,
    pub flash_attn: bool,
    pub mtp_used: bool,
    pub mtp_drafted_tokens: usize,
    pub mtp_accepted_tokens: usize,
}
impl LocalInference {
    /// Diagnostics for this instance's latest inference; contains no prompt text.
    pub fn inference_stats(&self) -> InferenceStats {
        self.state
            .last_stats
            .lock()
            .map(|value| value.clone())
            .unwrap_or_default()
    }
}
