use super::LocalInference;
use mikomai_core::error::{CoreError, CoreResult};
use mikomai_llm::{InferenceCapabilities, LocalModelBackend, ModelAvailability, TokenLimits};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

impl LocalModelBackend for LocalInference {
    fn cancellation_flag(&self) -> &AtomicBool {
        LocalInference::cancellation_flag(self)
    }
    fn cancel(&self) {
        LocalInference::cancel(self);
    }
    fn reset_cancellation(&self) {
        LocalInference::reset_cancellation(self);
    }
    fn load(&self, path: &Path) -> CoreResult<String> {
        LocalInference::load(self, path).map_err(CoreError::internal)
    }
    fn unload(&self) -> CoreResult<()> {
        LocalInference::unload(self).map_err(CoreError::internal)
    }
    fn status(&self) -> CoreResult<String> {
        LocalInference::status(self).map_err(CoreError::internal)
    }
    fn active_backend(&self) -> String {
        LocalInference::active_backend(self)
    }
    fn set_params(
        &self,
        temperature: f32,
        repetition_penalty: f32,
        n_ctx: u32,
        max_new_tokens: u32,
    ) -> CoreResult<String> {
        LocalInference::set_params(self, temperature, repetition_penalty, n_ctx, max_new_tokens)
            .map_err(CoreError::internal)
    }
    fn configure_vision(&self, enabled: bool, projector: Option<&Path>) -> CoreResult<String> {
        LocalInference::configure_vision(self, enabled, projector).map_err(CoreError::invalid_input)
    }
    fn configure_mtp(&self, enabled: bool, draft_model: Option<&Path>) -> CoreResult<String> {
        LocalInference::configure_mtp(self, enabled, draft_model).map_err(CoreError::invalid_input)
    }
    fn infer(&self, prompt: &str) -> CoreResult<String> {
        LocalInference::infer(self, prompt).map_err(CoreError::internal)
    }
    fn infer_constrained(&self, prompt: &str, grammar: &str) -> CoreResult<String> {
        LocalInference::infer_constrained(self, prompt, grammar).map_err(CoreError::internal)
    }
    fn score_choice_logits(
        &self,
        system: &str,
        prompt: &str,
        option_keys: &[String],
    ) -> CoreResult<Vec<f32>> {
        LocalInference::score_choice_logits(self, system, prompt, option_keys)
            .map_err(CoreError::internal)
    }
}

impl LocalInference {
    pub fn configure_vision(&self, enabled: bool, projector: Option<&Path>) -> CoreResult<String> {
        let mut config = self
            .state
            .vision
            .lock()
            .map_err(|_| CoreError::internal("Vision設定を更新できません"))?;
        *config = None;
        let path = if enabled {
            let path = projector.filter(|p| p.is_file()).ok_or_else(|| {
                CoreError::invalid_input("対応するmmproj GGUFファイルを指定してください")
            })?;
            if path.extension().and_then(|s| s.to_str()) != Some("gguf") {
                return Err(CoreError::internal(
                    "mmprojはGGUFファイルを指定してください",
                ));
            }
            Some(path.to_path_buf())
        } else {
            None
        };
        *config = path;
        Ok("Vision設定を更新しました".into())
    }

    pub fn configure_mtp(&self, enabled: bool, draft_model: Option<&Path>) -> CoreResult<String> {
        let mut configured = self
            .state
            .mtp_model_path
            .lock()
            .map_err(|_| CoreError::internal("MTP設定を更新できません"))?;
        if !enabled {
            self.state.mtp_enabled.store(false, Ordering::Relaxed);
            *configured = None;
            return Ok("MTPを無効化しました".into());
        }
        let path = match draft_model {
            Some(path) => {
                if !path.is_file() {
                    return Err(CoreError::not_found(format!(
                        "MTP drafter file does not exist: {}",
                        path.display()
                    )));
                }
                if path.extension().and_then(|s| s.to_str()) != Some("gguf") {
                    return Err(CoreError::internal("MTP drafter must be a .gguf file"));
                }
                Some(path.to_path_buf())
            }
            None => None,
        };
        self.state.mtp_enabled.store(true, Ordering::Relaxed);
        *configured = path;
        Ok("MTP設定を更新しました".into())
    }
}
impl mikomai_core::port::InferencePort for LocalInference {
    fn cancel(&self) {
        LocalInference::cancel(self);
    }
    fn capabilities(&self) -> InferenceCapabilities {
        let limits = self
            .state
            .config
            .lock()
            .map(|config| TokenLimits {
                context_window: Some(config.n_ctx),
                max_output_tokens: Some(config.max_new_tokens),
            })
            .unwrap_or_default();
        InferenceCapabilities {
            token_limits: limits,
            ..InferenceCapabilities::default()
        }
    }

    fn availability(&self) -> ModelAvailability {
        match self.status() {
            Ok(path) if !path.is_empty() => ModelAvailability::Available,
            Ok(_) => ModelAvailability::Unavailable {
                reason: "GGUF model is not loaded".into(),
            },
            Err(reason) => ModelAvailability::Unavailable {
                reason: reason.to_string(),
            },
        }
    }

    fn complete<'a>(&'a self, prompt: &'a str) -> mikomai_core::port::PortFuture<'a, String> {
        Box::pin(async move { self.infer(prompt) })
    }
}
impl mikomai_core::port::StreamingInferencePort for LocalInference {
    fn complete_streaming(
        &self,
        prompt: &str,
        on_token: &mut dyn FnMut(&str, bool),
    ) -> CoreResult<String> {
        self.infer_streaming(prompt, on_token)
    }
}
impl mikomai_core::port::VisionPort for LocalInference {
    fn analyze<'a>(
        &'a self,
        request: &'a mikomai_core::vision::VisionRequest,
    ) -> mikomai_core::port::PortFuture<'a, String> {
        Box::pin(async move {
            if self.state.cancelled.load(Ordering::Relaxed) {
                return Err(CoreError::internal("画像解析を停止しました"));
            }
            let answer =
                self.infer_inner(&request.prompt, Some(request), None, false, |_, _| {})?;
            if self.state.cancelled.load(Ordering::Relaxed) {
                return Err(CoreError::internal("画像解析を停止しました"));
            }
            Ok(answer)
        })
    }
}

// Avoid the native template detector's C++ exception path for Gemma 4, whose
// <|turn> format is not recognized by this llama.cpp template renderer.
pub(super) fn format_vision_chat(template: &str, system: &str, user: &str) -> CoreResult<String> {
    if template.contains("<|turn>") {
        Ok(format!(
            "<|turn>system\n{system}<turn|>\n<|turn>user\n{user}<turn|>\n<|turn>model\n"
        ))
    } else {
        Err(CoreError::internal("現在のローカルVision推論はGemma 4のチャット形式に対応しています。対応するモデルとmmprojを選択してください"))
    }
}
