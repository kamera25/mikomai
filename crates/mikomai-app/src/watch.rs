//! Watch lifecycle, scheduler and native notification adapters.
use crate::bridge::{
    error_result, result, MikomaiResult, MikomaiToolCallback, MikomaiWatchNotificationCallback,
};
use crate::runtime_support::portable_runtime;
use crate::service::shared_service;
pub use mikomai_core::watch as domain;
use std::ffi::{c_char, CStr, CString};
use std::sync::{Arc, Mutex};

pub(crate) struct FfiWatchRuntime {
    service: Arc<mikomai_adapters::portable_watch::PortableWatchService>,
    scheduler: Option<mikomai_adapters::portable_watch::WatchSchedulerHandle>,
    executor: Arc<FfiWatchPrimitiveExecutor>,
    sink: Arc<FfiWatchNotificationSink>,
}

pub(super) fn watch_runtime() -> Arc<Mutex<Option<FfiWatchRuntime>>> {
    shared_service()
        .watch_runtime
        .get_or_init(|| Arc::new(Mutex::new(None)))
        .clone()
}

struct FfiWatchPrimitiveExecutor {
    engine: std::sync::Weak<crate::api::Engine>,
    callback: MikomaiToolCallback,
    context: usize,
}

impl mikomai_adapters::portable_watch::WatchPrimitiveExecutor for FfiWatchPrimitiveExecutor {
    fn execute<'a>(
        &'a self,
        call: &'a mikomai_adapters::portable_watch::CallStep,
    ) -> mikomai_adapters::portable_watch::WatchFuture<'a, Result<serde_json::Value, String>> {
        Box::pin(async move {
            let tool_id = CString::new("get_state").unwrap();
            let target = serde_json::json!({"hostname": call.args.device});
            let target = CString::new(target.to_string()).map_err(|error| error.to_string())?;
            let args =
                CString::new(serde_json::json!({"resource":"cpu","watch_run":true}).to_string())
                    .map_err(|error| error.to_string())?;
            let mut output = vec![0_i8; 16 * 1024];
            let engine = self
                .engine
                .upgrade()
                .ok_or("Watch service has been released")?;
            let status = engine.with_scope(|| unsafe {
                (self.callback)(
                    tool_id.as_ptr(),
                    target.as_ptr(),
                    args.as_ptr(),
                    output.as_mut_ptr(),
                    output.len(),
                    self.context as *mut std::ffi::c_void,
                )
            });
            let response = unsafe { CStr::from_ptr(output.as_ptr()) }
                .to_string_lossy()
                .into_owned();
            if status != 0 {
                return Err(if response.trim().is_empty() {
                    "CPU watch probe failed in the Swift transport".into()
                } else {
                    response
                });
            }
            let response: serde_json::Value = serde_json::from_str(&response)
                .map_err(|error| format!("CPU watch callback returned invalid JSON: {error}"))?;
            if response.get("success").and_then(serde_json::Value::as_bool) != Some(true) {
                return Err(response
                    .get("output")
                    .and_then(serde_json::Value::as_str)
                    .filter(|output| !output.trim().is_empty())
                    .unwrap_or("CPU watch probe failed")
                    .to_string());
            }
            let output = response
                .get("output")
                .and_then(serde_json::Value::as_str)
                .filter(|output| !output.trim().is_empty())
                .ok_or_else(|| "CPU watch probe returned an empty output".to_string())?;
            let output: serde_json::Value = serde_json::from_str(output)
                .map_err(|error| format!("CPU watch probe returned invalid usage JSON: {error}"))?;
            let usage = output
                .get("usage")
                .and_then(serde_json::Value::as_f64)
                .filter(|usage| usage.is_finite() && (0.0..=100.0).contains(usage))
                .ok_or_else(|| {
                    "CPU watch probe did not return numeric usage in 0..=100".to_string()
                })?;
            Ok(serde_json::json!({"usage":usage}))
        })
    }
}

struct FfiWatchNotificationSink {
    _listener: Option<Arc<crate::owned_bridge::WatchListener>>,
    callback: MikomaiWatchNotificationCallback,
    context: usize,
}

impl mikomai_adapters::portable_watch::WatchNotificationSink for FfiWatchNotificationSink {
    fn notify(
        &self,
        notification: &mikomai_adapters::portable_watch::WatchNotification,
    ) -> Result<(), String> {
        let payload =
            CString::new(serde_json::to_string(notification).map_err(|error| error.to_string())?)
                .map_err(|error| error.to_string())?;
        unsafe {
            (self.callback)(payload.as_ptr(), self.context as *mut std::ffi::c_void);
        }
        Ok(())
    }
}

fn active_watch_service(
) -> Result<Arc<mikomai_adapters::portable_watch::PortableWatchService>, String> {
    watch_runtime()
        .lock()
        .map_err(|_| "Watch runtime state is unavailable".to_string())?
        .as_ref()
        .map(|runtime| runtime.service.clone())
        .ok_or_else(|| "Watch scheduler has not been started".to_string())
}

pub unsafe fn mikomai_watch_start(
    tool_callback: Option<MikomaiToolCallback>,
    notification_callback: Option<MikomaiWatchNotificationCallback>,
    context: *mut std::ffi::c_void,
) -> MikomaiResult {
    if tool_callback.is_none() || notification_callback.is_none() {
        return error_result("Both native Watch callbacks are required".into());
    }
    let caught = std::panic::catch_unwind(|| {
        let state_owner = watch_runtime();
        let mut state = state_owner
            .lock()
            .map_err(|_| "Watch runtime state is unavailable".to_string())?;
        if state.is_some() {
            return Err("Watch scheduler is already started".into());
        }
        let watches = serde_json::from_value(
            shared_service()
                .load_document("watches")?
                .unwrap_or(serde_json::json!([])),
        )
        .map_err(|e| e.to_string())?;
        let owner = Arc::downgrade(&shared_service());
        let service = Arc::new(
            mikomai_adapters::portable_watch::PortableWatchService::with_store(
                watches,
                Arc::new(move |watches| {
                    owner
                        .upgrade()
                        .ok_or("Watch service has been released")?
                        .save_internal(
                            "watches",
                            &serde_json::to_value(watches).map_err(|e| e.to_string())?,
                        )
                }),
            )?,
        );
        let executor = Arc::new(FfiWatchPrimitiveExecutor {
            engine: Arc::downgrade(&crate::api::current_engine()),
            callback: tool_callback.unwrap(),
            context: context as usize,
        });
        let sink = Arc::new(FfiWatchNotificationSink {
            _listener: shared_service().watch_listener.get().cloned(),
            callback: notification_callback.unwrap(),
            context: context as usize,
        });
        let scheduler = portable_runtime()?.block_on(async {
            service.clone().start(
                executor.clone(),
                sink.clone(),
                std::time::Duration::from_secs(1),
            )
        })?;
        *state = Some(FfiWatchRuntime {
            service,
            scheduler: Some(scheduler),
            executor,
            sink,
        });
        Ok("Watch scheduler started".to_string())
    });
    match caught {
        Ok(Ok(message)) => result(0, message),
        Ok(Err(error)) => error_result(error),
        Err(_) => error_result("Watch scheduler start failed unexpectedly".into()),
    }
}

pub fn mikomai_watch_stop() -> MikomaiResult {
    let caught = std::panic::catch_unwind(|| {
        let state_owner = watch_runtime();
        let state = state_owner
            .lock()
            .map_err(|_| "Watch runtime state is unavailable".to_string())?
            .take();
        if let Some(mut state) = state {
            if let Some(scheduler) = state.scheduler.take() {
                portable_runtime()?.block_on(scheduler.stop())?;
            }
        }
        Ok("Watch scheduler stopped".to_string())
    });
    match caught {
        Ok(Ok(message)) => result(0, message),
        Ok(Err(error)) => error_result(error),
        Err(_) => error_result("Watch scheduler stop failed unexpectedly".into()),
    }
}

pub unsafe fn mikomai_watch_run_now(id: *const c_char) -> MikomaiResult {
    if id.is_null() {
        return error_result("Watch id must not be null".into());
    }
    let caught = std::panic::catch_unwind(|| {
        let id = CStr::from_ptr(id)
            .to_str()
            .map_err(|error| error.to_string())?;
        let id = uuid::Uuid::parse_str(id).map_err(|error| error.to_string())?;
        let (service, executor, sink) = {
            let state_owner = watch_runtime();
            let state = state_owner
                .lock()
                .map_err(|_| "Watch runtime state is unavailable".to_string())?;
            let state = state
                .as_ref()
                .ok_or_else(|| "Watch scheduler has not been started".to_string())?;
            (
                state.service.clone(),
                state.executor.clone(),
                state.sink.clone(),
            )
        };
        let record =
            portable_runtime()?.block_on(service.run_now(id, executor.as_ref(), sink.as_ref()))?;
        serde_json::to_string(&record).map_err(|error| error.to_string())
    });
    match caught {
        Ok(Ok(value)) => result(0, value),
        Ok(Err(error)) => error_result(error),
        Err(_) => error_result("Watch execution failed unexpectedly".into()),
    }
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub enum WatchMutation {
    Create {
        request: mikomai_core::watch::CreateWatchRequest,
    },
    Update {
        id: String,
        request: mikomai_core::watch::UpdateWatchRequest,
    },
    SetEnabled {
        id: String,
        enabled: bool,
    },
    Delete {
        id: String,
    },
}
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct WatchChangeRecord {
    pub id: String,
    pub definition: Option<mikomai_core::watch::WatchDefinition>,
}
impl WatchMutation {
    pub(crate) fn validate(&self) -> Result<(), crate::error::AppError> {
        use crate::error::{AppError, ErrorCode};
        let invalid = |e| AppError::new(ErrorCode::InvalidInput, false, e);
        let (id, request) = match self {
            Self::Create { request } => (None, Some((&request.name, &request.ir))),
            Self::Update { id, request } => (Some(id), Some((&request.name, &request.ir))),
            Self::SetEnabled { id, .. } | Self::Delete { id } => (Some(id), None),
        };
        if let Some(id) = id {
            uuid::Uuid::parse_str(id).map_err(|_| invalid("invalid watch id".to_owned()))?;
        }
        if let Some((name, ir)) = request {
            if name.trim().is_empty() {
                return Err(invalid("Watch name is required".to_owned()));
            }
            ir.validate().map_err(invalid)?;
        }
        Ok(())
    }
    pub(crate) fn apply(self) -> Result<WatchChangeRecord, String> {
        let service = active_watch_service()?;
        let definition = match self {
            Self::Create { request } => service.create(request)?,
            Self::Update { id, request } => service.update(
                uuid::Uuid::parse_str(&id).map_err(|e| e.to_string())?,
                request,
            )?,
            Self::SetEnabled { id, enabled } => {
                let id = uuid::Uuid::parse_str(&id).map_err(|e| e.to_string())?;
                if enabled {
                    service.enable(id)?
                } else {
                    service.disable(id)?
                }
            }
            Self::Delete { id } => {
                let parsed = uuid::Uuid::parse_str(&id).map_err(|e| e.to_string())?;
                service.delete(parsed)?;
                return Ok(WatchChangeRecord {
                    id: parsed.to_string(),
                    definition: None,
                });
            }
        };
        Ok(WatchChangeRecord {
            id: definition.id.to_string(),
            definition: Some(definition),
        })
    }
}
pub(crate) fn load_definitions(
    service: &crate::MikomaiService,
) -> Result<Vec<mikomai_core::watch::WatchDefinition>, crate::error::AppError> {
    let value = service
        .load_document("watches")
        .map_err(crate::error::AppError::storage)?
        .unwrap_or(serde_json::json!([]));
    let watches: Vec<mikomai_core::watch::WatchDefinition> = serde_json::from_value(value)
        .map_err(|e| crate::error::AppError::storage(e.to_string()))?;
    for watch in &watches {
        watch
            .ir
            .validate()
            .map_err(crate::error::AppError::storage)?;
    }
    Ok(watches)
}

#[cfg(test)]
mod typed_tests {
    use super::*;
    use crate::api::{Command, Engine, TaskState};
    use crate::event_payload::TaskEventPayload;
    use crate::queries::{Query, QueryResponse};
    use domain::*;

    unsafe extern "C" fn unused_probe(
        _: *const c_char,
        _: *const c_char,
        _: *const c_char,
        _: *mut c_char,
        _: usize,
        _: *mut std::ffi::c_void,
    ) -> i32 {
        1
    }
    unsafe extern "C" fn unused_notice(_: *const c_char, _: *mut std::ffi::c_void) {}

    fn request() -> CreateWatchRequest {
        CreateWatchRequest {
            name: "監視の契約".into(),
            ir: ExecutionIr {
                version: 1,
                schedule: EverySchedule {
                    every: "60s".into(),
                },
                steps: vec![
                    ExecutionStep::Call(CallStep {
                        id: "cpu".into(),
                        call: PrimitiveName::GetState,
                        args: GetStateArgs {
                            device: "router-a".into(),
                            resource: WatchResource::Cpu,
                        },
                    }),
                    ExecutionStep::When(WhenStep {
                        when: Comparison {
                            left: Reference {
                                path: "cpu.usage".into(),
                            },
                            operator: ComparisonOperator::Gt,
                            right: 80.0,
                        },
                        then_actions: vec![
                            NotificationAction {
                                call: "notify".into(),
                                args: NotificationArgs {
                                    message: "CPU警告\n確認してください".into(),
                                },
                            },
                            NotificationAction {
                                call: "notify".into(),
                                args: NotificationArgs {
                                    message: "追加通知".into(),
                                },
                            },
                        ],
                    }),
                ],
            },
        }
    }
    fn wait(engine: &Arc<Engine>, id: &str) -> crate::api::Snapshot {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        loop {
            let snapshot = engine.query(id).unwrap();
            if matches!(
                snapshot.state,
                TaskState::Completed
                    | TaskState::Failed
                    | TaskState::Cancelled
                    | TaskState::Unknown
            ) {
                return snapshot;
            }
            assert!(std::time::Instant::now() < deadline, "watch task timed out");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }
    fn change(engine: &Arc<Engine>, mutation: WatchMutation) -> (String, WatchChangeRecord) {
        let id = engine.submit(Command::MutateWatch { mutation }).unwrap();
        let snapshot = wait(engine, &id);
        assert_eq!(snapshot.state, TaskState::Completed, "{}", snapshot.result);
        assert!(snapshot.result.is_empty());
        assert_eq!(
            snapshot
                .events
                .iter()
                .filter(|e| e.kind == crate::event_kind::TaskEventKind::WatchChanged)
                .count(),
            1
        );
        let record = snapshot
            .events
            .into_iter()
            .find_map(|e| match e.payload {
                TaskEventPayload::WatchChange { change } => Some(change),
                _ => None,
            })
            .unwrap();
        (id, record)
    }
    fn list(engine: &Arc<Engine>) -> Vec<WatchDefinition> {
        match engine.query_request(Query::LoadWatches).unwrap() {
            QueryResponse::Watches { definitions } => definitions,
            _ => panic!("wrong query response"),
        }
    }
    #[test]
    fn typed_watch_mutations_validate_journal_and_reload_canonical_definitions() {
        let path =
            std::env::temp_dir().join(format!("mikomai-test-watch-typed-{}", uuid::Uuid::new_v4()));
        let owner = Arc::new(crate::MikomaiService::at(&path));
        let engine = Arc::new(Engine::new(owner.clone()));
        let reader = Arc::new(Engine::new(Arc::new(crate::MikomaiService::at(&path))));
        assert!(list(&engine).is_empty());
        for mutation in [
            WatchMutation::Delete { id: "bad".into() },
            WatchMutation::Create {
                request: CreateWatchRequest {
                    name: " ".into(),
                    ..request()
                },
            },
            WatchMutation::Create {
                request: CreateWatchRequest {
                    ir: ExecutionIr {
                        version: 2,
                        ..request().ir
                    },
                    ..request()
                },
            },
        ] {
            assert_eq!(
                engine
                    .submit(Command::MutateWatch { mutation })
                    .unwrap_err()
                    .code,
                crate::error::ErrorCode::InvalidInput
            );
        }
        let inactive = engine
            .submit(Command::MutateWatch {
                mutation: WatchMutation::Create { request: request() },
            })
            .unwrap();
        assert_eq!(wait(&engine, &inactive).state, TaskState::Failed);
        assert!(list(&engine).is_empty());
        engine.with_scope(|| {
            assert!(crate::bridge::consume_result(unsafe {
                mikomai_watch_start(
                    Some(unused_probe),
                    Some(unused_notice),
                    std::ptr::null_mut(),
                )
            })
            .is_ok());
        });
        let (task, created) = change(&engine, WatchMutation::Create { request: request() });
        let definition = created.definition.unwrap();
        assert_eq!(definition.ir, request().ir);
        assert_eq!(list(&reader), vec![definition.clone()]);
        let journal = reader.query(&task).unwrap();
        assert_eq!(journal.state, TaskState::Completed);
        assert!(journal.events.iter().any(|e| matches!(&e.payload, TaskEventPayload::WatchChange { change } if change.id == definition.id.to_string())));
        let id = definition.id.to_string();
        let (_, disabled) = change(
            &engine,
            WatchMutation::SetEnabled {
                id: id.clone(),
                enabled: false,
            },
        );
        assert_eq!(disabled.definition.unwrap().status, WatchStatus::Disabled);
        let update = UpdateWatchRequest {
            name: "更新した監視".into(),
            ir: request().ir,
        };
        let (_, updated) = change(
            &engine,
            WatchMutation::Update {
                id: id.clone(),
                request: update.clone(),
            },
        );
        let updated = updated.definition.unwrap();
        assert_eq!(updated.name, update.name);
        assert_eq!(updated.status, WatchStatus::Disabled);
        assert_eq!(list(&reader), vec![updated]);
        let (_, enabled) = change(
            &engine,
            WatchMutation::SetEnabled {
                id: id.clone(),
                enabled: true,
            },
        );
        assert_eq!(enabled.definition.unwrap().status, WatchStatus::Enabled);
        let concurrent: Vec<_> = (0..2)
            .map(|_| {
                engine
                    .submit(Command::MutateWatch {
                        mutation: WatchMutation::Create { request: request() },
                    })
                    .unwrap()
            })
            .collect();
        for task in concurrent {
            assert_eq!(wait(&engine, &task).state, TaskState::Completed);
        }
        assert_eq!(list(&reader).len(), 3);
        for watch in list(&engine) {
            let (_, deleted) = change(
                &engine,
                WatchMutation::Delete {
                    id: watch.id.to_string(),
                },
            );
            assert!(deleted.definition.is_none());
        }
        assert!(list(&reader).is_empty());
        engine.with_scope(|| {
            assert!(crate::bridge::consume_result(mikomai_watch_stop()).is_ok());
        });
        owner
            .save_internal("watches", &serde_json::json!({"invalid":true}))
            .unwrap();
        assert!(
            matches!(reader.query_request(Query::LoadWatches), Err(e) if e.code == crate::error::ErrorCode::Storage)
        );
    }
}
