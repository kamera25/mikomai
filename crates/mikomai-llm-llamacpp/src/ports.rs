use super::LocalInference;
use mikomai_llm::{InferenceCapabilities, ModelAvailability, TokenLimits};
use std::path::Path;
use std::sync::atomic::Ordering;

impl LocalInference {
    pub fn configure_vision(
        &self,
        enabled: bool,
        projector: Option<&Path>,
    ) -> Result<String, String> {
        let mut config = self
            .state
            .vision
            .lock()
            .map_err(|_| "Vision設定を更新できません".to_string())?;
        *config = None;
        let path = if enabled {
            let path = projector
                .filter(|p| p.is_file())
                .ok_or("対応するmmproj GGUFファイルを指定してください")?;
            if path.extension().and_then(|s| s.to_str()) != Some("gguf") {
                return Err("mmprojはGGUFファイルを指定してください".into());
            }
            Some(path.to_path_buf())
        } else {
            None
        };
        *config = path;
        Ok("Vision設定を更新しました".into())
    }

    pub fn configure_mtp(
        &self,
        enabled: bool,
        draft_model: Option<&Path>,
    ) -> Result<String, String> {
        let mut configured = self
            .state
            .mtp_model_path
            .lock()
            .map_err(|_| "MTP設定を更新できません".to_string())?;
        if !enabled {
            self.state.mtp_enabled.store(false, Ordering::Relaxed);
            *configured = None;
            return Ok("MTPを無効化しました".into());
        }
        let path = match draft_model {
            Some(path) => {
                if !path.is_file() {
                    return Err(format!(
                        "MTP drafter file does not exist: {}",
                        path.display()
                    ));
                }
                if path.extension().and_then(|s| s.to_str()) != Some("gguf") {
                    return Err("MTP drafter must be a .gguf file".into());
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
            Err(reason) => ModelAvailability::Unavailable { reason },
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
    ) -> Result<String, String> {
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
                return Err("画像解析を停止しました".into());
            }
            let answer = self.infer_inner(&request.prompt, Some(request), None, |_, _| {})?;
            if self.state.cancelled.load(Ordering::Relaxed) {
                return Err("画像解析を停止しました".into());
            }
            Ok(answer)
        })
    }
}

// Avoid the native template detector's C++ exception path for Gemma 4, whose
// <|turn> format is not recognized by this llama.cpp template renderer.
pub(super) fn format_vision_chat(
    template: &str,
    system: &str,
    user: &str,
) -> Result<String, String> {
    if template.contains("<|turn>") {
        Ok(format!(
            "<|turn>system\n{system}<turn|>\n<|turn>user\n{user}<turn|>\n<|turn>model\n"
        ))
    } else {
        Err("現在のローカルVision推論はGemma 4のチャット形式に対応しています。対応するモデルとmmprojを選択してください".into())
    }
}
