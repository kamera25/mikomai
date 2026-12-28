//! Typed model configuration and service-owned runtime state.
use crate::{
    error::{AppError, AppResult, ErrorCode},
    settings::RuntimeLlmBackend,
    MikomaiService,
};
use serde::{Deserialize, Serialize};
use std::{path::Path, sync::atomic::Ordering};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ModelConfiguration {
    pub backend: RuntimeLlmBackend,
    pub model_path: Option<String>,
    pub temperature: f32,
    pub repetition_penalty: f32,
    pub context_tokens: u32,
    pub max_output_tokens: u32,
    pub vision_enabled: bool,
    pub projector_path: Option<String>,
    pub mtp_enabled: bool,
    pub mtp_model_path: Option<String>,
}
impl ModelConfiguration {
    pub fn validate(&self) -> Result<(), AppError> {
        if !(0.0..=2.0).contains(&self.temperature)
            || !(0.5..=2.0).contains(&self.repetition_penalty)
            || !(512..=32768).contains(&self.context_tokens)
            || !(1..=8192).contains(&self.max_output_tokens)
        {
            return Err(AppError::new(
                ErrorCode::InvalidInput,
                false,
                "invalid inference parameters",
            ));
        }
        for path in [&self.model_path, &self.projector_path, &self.mtp_model_path]
            .into_iter()
            .flatten()
        {
            if path.trim().is_empty() || path.contains('\0') {
                return Err(AppError::new(
                    ErrorCode::InvalidInput,
                    false,
                    "model paths must be nonempty and contain no NUL",
                ));
            }
        }
        if self.backend == RuntimeLlmBackend::Apple && self.model_path.is_some() {
            return Err(AppError::new(
                ErrorCode::InvalidInput,
                false,
                "Apple backend does not accept a GGUF model path",
            ));
        }
        if self.backend == RuntimeLlmBackend::Llamacpp
            && self.vision_enabled
            && self.projector_path.is_none()
        {
            return Err(AppError::new(
                ErrorCode::InvalidInput,
                false,
                "Vision requires a projector path",
            ));
        }
        Ok(())
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ModelReadiness {
    Available,
    NotLoaded,
    Unavailable,
    Unknown,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ModelStatusRecord {
    pub backend: RuntimeLlmBackend,
    pub readiness: ModelReadiness,
    pub model_path: Option<String>,
    pub reason: Option<String>,
}

pub fn load(service: &MikomaiService, path: &str) -> AppResult<String> {
    let path = crate::runtime_support::expand_tilde(Path::new(path));
    let loaded = service.llama.load(&path)?;
    service.apple_selected.store(false, Ordering::Relaxed);
    Ok(loaded)
}
pub fn configure(service: &MikomaiService, config: ModelConfiguration) -> AppResult<()> {
    config
        .validate()
        .map_err(|e| AppError::internal(e.to_string()))?;
    match config.backend {
        RuntimeLlmBackend::Apple => {
            // Retain an unavailable selection, never silently use a loaded GGUF.
            service.apple_selected.store(true, Ordering::Relaxed);
            let status = status(service)?;
            if status.readiness != ModelReadiness::Available {
                return Err(AppError::invalid_state(
                    status
                        .reason
                        .unwrap_or_else(|| "Apple model is unavailable".into()),
                ));
            }
        }
        RuntimeLlmBackend::Llamacpp => {
            let projector = config
                .projector_path
                .as_ref()
                .map(|p| crate::runtime_support::expand_tilde(Path::new(p)));
            let mtp_model = config
                .mtp_model_path
                .as_ref()
                .map(|p| crate::runtime_support::expand_tilde(Path::new(p)));
            service
                .llama
                .configure_vision(config.vision_enabled, projector.as_deref())?;
            service
                .llama
                .configure_mtp(config.mtp_enabled, mtp_model.as_deref())?;
            service.llama.set_params(
                config.temperature,
                config.repetition_penalty,
                config.context_tokens,
                config.max_output_tokens,
            )?;
            service.apple_selected.store(false, Ordering::Relaxed);
            if let Some(path) = config.model_path {
                load(service, &path)?;
            }
        }
    }
    Ok(())
}
pub fn status(service: &MikomaiService) -> AppResult<ModelStatusRecord> {
    if service.apple_selected.load(Ordering::Relaxed) {
        #[cfg(target_os = "macos")]
        let (readiness, reason) = {
            use mikomai_core::port::{InferencePort, ModelAvailability};
            let availability = match mikomai_adapters::apple::AppleInference::with_cancellation(
                "",
                service.apple_cancellation.clone(),
            ) {
                Ok(model) => model.availability(),
                Err(reason) => ModelAvailability::Unavailable {
                    reason: reason.to_string(),
                },
            };
            match availability {
                ModelAvailability::Available => (ModelReadiness::Available, None),
                ModelAvailability::Unavailable { reason } => {
                    (ModelReadiness::Unavailable, Some(reason))
                }
                ModelAvailability::Unknown => (
                    ModelReadiness::Unknown,
                    Some("AFM 3 Core の利用可否を確認できません".into()),
                ),
            }
        };
        #[cfg(not(target_os = "macos"))]
        let (readiness, reason) = (
            ModelReadiness::Unavailable,
            Some("AFM 3 Core は macOS 27 以降で利用できます".into()),
        );
        return Ok(ModelStatusRecord {
            backend: RuntimeLlmBackend::Apple,
            readiness,
            model_path: None,
            reason,
        });
    }
    let path = service.llama.status()?;
    let model_path = (!path.is_empty()).then_some(path);
    Ok(ModelStatusRecord {
        backend: RuntimeLlmBackend::Llamacpp,
        readiness: if model_path.is_some() {
            ModelReadiness::Available
        } else {
            ModelReadiness::NotLoaded
        },
        model_path,
        reason: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        api::{Command, TaskState},
        queries::{Query, QueryResponse},
    };
    use std::time::{Duration, Instant};
    fn config() -> ModelConfiguration {
        ModelConfiguration {
            backend: RuntimeLlmBackend::Llamacpp,
            model_path: None,
            temperature: 0.3,
            repetition_penalty: 1.1,
            context_tokens: 2048,
            max_output_tokens: 128,
            vision_enabled: false,
            projector_path: None,
            mtp_enabled: true,
            mtp_model_path: None,
        }
    }
    fn wait(engine: &crate::api::Engine, id: &str) -> crate::api::Snapshot {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let snapshot = engine.query(id).unwrap();
            if snapshot.state.is_terminal() {
                return snapshot;
            }
            assert!(Instant::now() < deadline, "configuration did not end");
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    #[test]
    fn rejects_invalid_configuration_before_journaling() {
        let engine = crate::api::test_engine();
        let mut invalid = vec![];
        for temperature in [f32::NAN, f32::INFINITY, -0.1, 2.1] {
            let mut value = config();
            value.temperature = temperature;
            invalid.push(value);
        }
        let mut value = config();
        value.context_tokens = 0;
        invalid.push(value);
        let mut value = config();
        value.max_output_tokens = 8193;
        invalid.push(value);
        let mut value = config();
        value.repetition_penalty = 0.0;
        invalid.push(value);
        let mut value = config();
        value.vision_enabled = true;
        invalid.push(value);
        let mut value = config();
        value.model_path = Some("\0model.gguf".into());
        invalid.push(value);
        let mut value = config();
        value.backend = RuntimeLlmBackend::Apple;
        value.model_path = Some("model.gguf".into());
        invalid.push(value);
        for configuration in invalid {
            assert_eq!(
                engine
                    .submit(Command::ConfigureModel { configuration })
                    .unwrap_err()
                    .code,
                ErrorCode::InvalidInput
            );
        }
        assert!(engine.service.load_document("tasks").unwrap().is_none());
    }
    #[test]
    fn owned_configuration_and_failed_load_keep_other_services_unchanged() {
        let first = crate::api::test_engine();
        let second = crate::api::test_engine();
        let untouched = second.service.llama.capabilities().token_limits;
        let id = first
            .submit(Command::ConfigureModel {
                configuration: config(),
            })
            .unwrap();
        let snapshot = wait(&first, &id);
        assert_eq!(snapshot.state, TaskState::Completed);
        assert_eq!(
            snapshot
                .events
                .iter()
                .filter(|e| e.kind == crate::api::TaskEventKind::Completed)
                .count(),
            1
        );
        assert_eq!(
            first
                .service
                .llama
                .capabilities()
                .token_limits
                .context_window,
            Some(2048)
        );
        assert_eq!(
            second
                .service
                .llama
                .capabilities()
                .token_limits
                .context_window,
            untouched.context_window
        );
        let mut configuration = config();
        configuration.model_path = Some("/nonexistent/mikomai-model-test.gguf".into());
        let id = first
            .submit(Command::ConfigureModel { configuration })
            .unwrap();
        let failed = wait(&first, &id);
        assert_eq!(failed.state, TaskState::Failed);
        assert!(failed.result.contains("does not exist"));
        let QueryResponse::ModelStatus { status } =
            first.query_request(Query::ModelStatus).unwrap()
        else {
            panic!("wrong result")
        };
        assert_eq!(status.readiness, ModelReadiness::NotLoaded);
        assert_eq!(status.model_path, None);
        assert_eq!(status.backend, RuntimeLlmBackend::Llamacpp);
        let mut apple = config();
        apple.backend = RuntimeLlmBackend::Apple;
        let id = first
            .submit(Command::ConfigureModel {
                configuration: apple,
            })
            .unwrap();
        wait(&first, &id);
        assert_eq!(status_of(&first).backend, RuntimeLlmBackend::Apple);
        assert_eq!(status_of(&second).backend, RuntimeLlmBackend::Llamacpp);
        assert_eq!(status_of(&first).model_path, None);
    }
    #[test]
    fn configuration_submission_order_and_queued_cancellation_are_preserved() {
        let engine = crate::api::test_engine();
        let blocker = mikomai_core::block_on(engine.service.reserve_model_configuration()).unwrap();
        let mut ids = vec![];
        for index in 1..=16 {
            let mut configuration = config();
            configuration.context_tokens = 512 * index;
            ids.push(
                engine
                    .submit(Command::ConfigureModel { configuration })
                    .unwrap(),
            );
        }
        assert!(ids
            .iter()
            .all(|id| engine.query(id).unwrap().state == TaskState::Queued));
        engine.cancel(&ids[7]).unwrap();
        assert_eq!(wait(&engine, &ids[7]).state, TaskState::Cancelled);
        drop(blocker);
        for (index, id) in ids.iter().enumerate() {
            assert_eq!(
                wait(&engine, id).state,
                if index == 7 {
                    TaskState::Cancelled
                } else {
                    TaskState::Completed
                }
            );
        }
        assert_eq!(
            engine
                .service
                .llama
                .capabilities()
                .token_limits
                .context_window,
            Some(8192)
        );
    }
    fn status_of(engine: &crate::api::Engine) -> ModelStatusRecord {
        let QueryResponse::ModelStatus { status } =
            engine.query_request(Query::ModelStatus).unwrap()
        else {
            panic!("wrong result")
        };
        status
    }
}
