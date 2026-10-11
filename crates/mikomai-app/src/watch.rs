//! Watch lifecycle, scheduler and native notification adapters.
use crate::bridge::{
    error_result, result, MikomaiResult, MikomaiToolCallback, MikomaiWatchNotificationCallback,
};
use crate::runtime_support::portable_runtime;
use crate::service::shared_service;
use std::ffi::{c_char, CStr, CString};
use std::path::PathBuf;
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
    storage_path: *const c_char,
    tool_callback: Option<MikomaiToolCallback>,
    notification_callback: Option<MikomaiWatchNotificationCallback>,
    context: *mut std::ffi::c_void,
) -> MikomaiResult {
    if storage_path.is_null() || tool_callback.is_none() || notification_callback.is_none() {
        return error_result("Watch storage path and both native callbacks are required".into());
    }
    let caught = std::panic::catch_unwind(|| {
        let path = PathBuf::from(
            CStr::from_ptr(storage_path)
                .to_str()
                .map_err(|error| error.to_string())?,
        );
        let state_owner = watch_runtime();
        let mut state = state_owner
            .lock()
            .map_err(|_| "Watch runtime state is unavailable".to_string())?;
        if state.is_some() {
            return Err("Watch scheduler is already started".into());
        }
        let _ = path; // Caller paths are no longer authoritative or imported.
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

pub fn mikomai_watch_list() -> MikomaiResult {
    match active_watch_service().and_then(|service| {
        serde_json::to_string(&service.list()?).map_err(|error| error.to_string())
    }) {
        Ok(value) => result(0, value),
        Err(error) => error_result(error),
    }
}

pub unsafe fn mikomai_watch_create(request_json: *const c_char) -> MikomaiResult {
    if request_json.is_null() {
        return error_result("Watch request must not be null".into());
    }
    let caught = std::panic::catch_unwind(|| {
        let request: mikomai_adapters::portable_watch::CreateWatchRequest = serde_json::from_str(
            CStr::from_ptr(request_json)
                .to_str()
                .map_err(|error| error.to_string())?,
        )
        .map_err(|error| format!("invalid Watch request: {error}"))?;
        let watch = active_watch_service()?.create(request)?;
        serde_json::to_string(&watch).map_err(|error| error.to_string())
    });
    match caught {
        Ok(Ok(value)) => result(0, value),
        Ok(Err(error)) => error_result(error),
        Err(_) => error_result("Watch creation failed unexpectedly".into()),
    }
}

pub unsafe fn mikomai_watch_update(
    id: *const c_char,
    request_json: *const c_char,
) -> MikomaiResult {
    if id.is_null() || request_json.is_null() {
        return error_result("Watch id and request are required".into());
    }
    let caught = std::panic::catch_unwind(|| {
        let id = CStr::from_ptr(id)
            .to_str()
            .map_err(|error| error.to_string())?;
        let id = uuid::Uuid::parse_str(id).map_err(|error| error.to_string())?;
        let request: mikomai_adapters::portable_watch::UpdateWatchRequest = serde_json::from_str(
            CStr::from_ptr(request_json)
                .to_str()
                .map_err(|error| error.to_string())?,
        )
        .map_err(|error| format!("invalid Watch request: {error}"))?;
        let watch = active_watch_service()?.update(id, request)?;
        serde_json::to_string(&watch).map_err(|error| error.to_string())
    });
    match caught {
        Ok(Ok(value)) => result(0, value),
        Ok(Err(error)) => error_result(error),
        Err(_) => error_result("Watch update failed unexpectedly".into()),
    }
}

fn set_watch_status(id: *const c_char, enabled: bool) -> MikomaiResult {
    if id.is_null() {
        return error_result("Watch id must not be null".into());
    }
    let caught = std::panic::catch_unwind(|| {
        let id = unsafe { CStr::from_ptr(id) }
            .to_str()
            .map_err(|error| error.to_string())?;
        let id = uuid::Uuid::parse_str(id).map_err(|error| error.to_string())?;
        let service = active_watch_service()?;
        let watch = if enabled {
            service.enable(id)?
        } else {
            service.disable(id)?
        };
        serde_json::to_string(&watch).map_err(|error| error.to_string())
    });
    match caught {
        Ok(Ok(value)) => result(0, value),
        Ok(Err(error)) => error_result(error),
        Err(_) => error_result("Watch status update failed unexpectedly".into()),
    }
}

pub unsafe fn mikomai_watch_enable(id: *const c_char) -> MikomaiResult {
    set_watch_status(id, true)
}

pub unsafe fn mikomai_watch_disable(id: *const c_char) -> MikomaiResult {
    set_watch_status(id, false)
}

pub unsafe fn mikomai_watch_delete(id: *const c_char) -> MikomaiResult {
    if id.is_null() {
        return error_result("Watch id must not be null".into());
    }
    let caught = std::panic::catch_unwind(|| {
        let id = CStr::from_ptr(id)
            .to_str()
            .map_err(|error| error.to_string())?;
        let id = uuid::Uuid::parse_str(id).map_err(|error| error.to_string())?;
        active_watch_service()?.delete(id)?;
        Ok("Watch deleted".to_string())
    });
    match caught {
        Ok(Ok(value)) => result(0, value),
        Ok(Err(error)) => error_result(error),
        Err(_) => error_result("Watch deletion failed unexpectedly".into()),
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
