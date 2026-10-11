//! Operation plan approval, execution claims and approved writes.
use crate::audit::audit_operation;
use crate::bridge::{error_result, mikomai_result_free, result, MikomaiResult};
use crate::device::strip_model_credentials;
use crate::service::shared_service;
use crate::{attachment_upload, operation_worker};
use mikomai_core::domain::{ChangePlanner, OperationGate, OperationPlan};
use std::collections::HashMap;
use std::ffi::{c_char, CStr};
#[cfg(test)]
use std::path::Path;
use std::sync::Mutex;

pub(super) fn operation_plans(
) -> Result<std::sync::Arc<Mutex<HashMap<String, OperationPlan>>>, String> {
    shared_service()
        .operation_plans
        .get_or_init(|| {
            let value = shared_service()
                .load_document("operations")?
                .unwrap_or(serde_json::json!({}));
            let plans: HashMap<String, OperationPlan> = serde_json::from_value(value)
                .map_err(|e| format!("invalid operation store: {e}"))?;
            Ok(std::sync::Arc::new(Mutex::new(plans)))
        })
        .as_ref()
        .cloned()
        .map_err(Clone::clone)
}

pub(super) fn generic_execution_claims(
) -> Result<std::sync::Arc<Mutex<std::collections::HashSet<String>>>, String> {
    shared_service()
        .generic_execution_claims
        .get_or_init(|| {
            let value = shared_service()
                .load_document("claims")?
                .unwrap_or(serde_json::json!([]));
            serde_json::from_value(value)
                .map(|claims| std::sync::Arc::new(Mutex::new(claims)))
                .map_err(|e| format!("invalid operation claims: {e}"))
        })
        .as_ref()
        .cloned()
        .map_err(Clone::clone)
}

#[cfg(test)]
pub(super) fn load_generic_execution_claims(path: &Path) -> std::collections::HashSet<String> {
    std::fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

fn persist_generic_execution_claims(
    claims: &std::collections::HashSet<String>,
) -> Result<(), String> {
    shared_service().save_internal(
        "claims",
        &serde_json::to_value(claims).map_err(|e| e.to_string())?,
    )
}

#[cfg(test)]
pub(super) fn persist_generic_execution_claims_at(
    path: &Path,
    claims: &std::collections::HashSet<String>,
) -> Result<(), String> {
    let directory = path
        .parent()
        .ok_or_else(|| "operation claim path is invalid".to_string())?;
    std::fs::create_dir_all(directory)
        .map_err(|error| format!("cannot create operation claim storage: {error}"))?;
    let temporary = path.with_extension("tmp");
    let bytes = serde_json::to_vec(claims)
        .map_err(|error| format!("cannot serialize operation claims: {error}"))?;
    std::fs::write(&temporary, bytes)
        .map_err(|error| format!("cannot persist operation claims: {error}"))?;
    std::fs::rename(&temporary, &path)
        .map_err(|error| format!("cannot replace operation claim storage: {error}"))
}

pub(super) fn persist_operation_plans(
    plans: &HashMap<String, OperationPlan>,
) -> Result<(), String> {
    shared_service().run(
        shared_service()
            .graph()?
            .save_operation_state(&serde_json::to_value(plans).map_err(|e| e.to_string())?),
    )?
}

pub(super) fn validate_native_config_command(command: &str) -> Result<(), String> {
    let trimmed = command.trim();
    if trimmed.is_empty() {
        return Err("Config command cannot be empty".into());
    }
    let disallowed = [
        ';', '|', '&', '$', '(', ')', '`', '>', '<', '\\', '\n', '\r', '"', '\'',
    ];
    for character in trimmed.chars() {
        if disallowed.contains(&character) {
            return Err(format!(
                "Config command contains forbidden character: '{character}'"
            ));
        }
        if !character.is_alphanumeric()
            && ![' ', '-', '_', '.', '/', ':', '?', '*', '[', ']', ','].contains(&character)
        {
            return Err(format!(
                "Config command contains unsafe character: '{character}'"
            ));
        }
    }
    Ok(())
}

/// Creates an immutable, hash-bound device change plan for the native desktop.
pub unsafe fn mikomai_operation_plan_create(
    target: *const c_char,
    target_snapshot_json: *const c_char,
    commands_json: *const c_char,
    rationale: *const c_char,
) -> MikomaiResult {
    if target.is_null()
        || target_snapshot_json.is_null()
        || commands_json.is_null()
        || rationale.is_null()
    {
        return error_result("operation plan fields must not be null".into());
    }
    let caught = std::panic::catch_unwind(|| {
        let target = CStr::from_ptr(target)
            .to_str()
            .map_err(|e| e.to_string())?
            .to_owned();
        if target.trim().is_empty() {
            return Err("a registered target device is required".into());
        }
        let target_snapshot: serde_json::Value = serde_json::from_str(
            CStr::from_ptr(target_snapshot_json)
                .to_str()
                .map_err(|e| e.to_string())?,
        )
        .map_err(|e| format!("invalid target snapshot: {e}"))?;
        let commands: Vec<String> = serde_json::from_str(
            CStr::from_ptr(commands_json)
                .to_str()
                .map_err(|e| e.to_string())?,
        )
        .map_err(|e| format!("invalid command list: {e}"))?;
        if commands.is_empty() || commands.iter().any(|line| line.trim().is_empty()) {
            return Err("at least one non-empty configuration command is required".into());
        }
        for command in &commands {
            validate_native_config_command(command)?;
        }
        let rationale = CStr::from_ptr(rationale)
            .to_str()
            .map_err(|e| e.to_string())?
            .to_owned();
        let plan = ChangePlanner::create(
            "network_config".into(),
            Some(target.clone()),
            serde_json::json!({"deviceName": target, "deviceSnapshot": target_snapshot, "commands": commands}),
            rationale,
        )?;
        let json = serde_json::to_string(&plan).map_err(|e| e.to_string())?;
        let plans_owner = operation_plans()?;
        let mut plans = plans_owner
            .lock()
            .map_err(|_| "operation plan state is unavailable".to_string())?;
        plans.insert(plan.id.to_string(), plan.clone());
        if let Err(error) = persist_operation_plans(&plans) {
            plans.remove(&plan.id.to_string());
            return Err(error);
        }
        audit_operation(
            &plan,
            "planned",
            &serde_json::json!({"rationale":&plan.rationale,"args":&plan.args}),
        );
        Ok(json)
    });
    match caught {
        Ok(Ok(v)) => result(0, v),
        Ok(Err(e)) => error_result(e),
        Err(_) => error_result("operation plan creation failed unexpectedly".into()),
    }
}

/// Creates an immutable plan for a non-config operation while keeping the
/// credential-bearing device snapshot outside model-controlled arguments.
pub unsafe fn mikomai_operation_plan_create_generic(
    target: *const c_char,
    tool_id: *const c_char,
    target_snapshot_json: *const c_char,
    args_json: *const c_char,
    rationale: *const c_char,
) -> MikomaiResult {
    if [target, tool_id, target_snapshot_json, args_json, rationale]
        .iter()
        .any(|value| value.is_null())
    {
        return error_result("operation plan fields must not be null".into());
    }
    let caught = std::panic::catch_unwind(|| {
        let text = |value: *const c_char| -> Result<String, String> {
            Ok(CStr::from_ptr(value)
                .to_str()
                .map_err(|e| e.to_string())?
                .to_owned())
        };
        let target = text(target)?;
        let tool_id = text(tool_id)?;
        let rationale = text(rationale)?;
        if target.trim().is_empty() || rationale.trim().is_empty() {
            return Err("a registered target and rationale are required".into());
        }
        if !matches!(
            tool_id.as_str(),
            "network_send_console_message"
                | "network_config"
                | "network_ftp_download"
                | "network_ftp_upload"
                | "network_tftp_download"
                | "network_tftp_upload"
        ) {
            return Err(format!(
                "generic approval plan does not allow tool `{tool_id}`"
            ));
        }
        let snapshot: serde_json::Value = serde_json::from_str(&text(target_snapshot_json)?)
            .map_err(|e| format!("invalid target snapshot: {e}"))?;
        let args: serde_json::Map<String, serde_json::Value> =
            serde_json::from_str::<serde_json::Value>(&text(args_json)?)
                .map_err(|e| format!("invalid operation arguments: {e}"))?
                .as_object()
                .cloned()
                .ok_or_else(|| "operation arguments must be an object".to_string())?;
        if args.len() > 64 {
            return Err("operation arguments exceed the limit".into());
        }
        let mut args_value = serde_json::Value::Object(args);
        strip_model_credentials(&mut args_value);
        let mut args = args_value
            .as_object()
            .cloned()
            .ok_or_else(|| "operation arguments must be an object".to_string())?;
        args.insert(
            "deviceName".into(),
            serde_json::Value::String(target.clone()),
        );
        args.insert("deviceSnapshot".into(), snapshot);
        let args = serde_json::Value::Object(args);
        let plan = ChangePlanner::create(tool_id, Some(target), args, rationale)?;
        let json = serde_json::to_string(&plan).map_err(|e| e.to_string())?;
        let plans_owner = operation_plans()?;
        let mut plans = plans_owner
            .lock()
            .map_err(|_| "operation plan state is unavailable".to_string())?;
        plans.insert(plan.id.to_string(), plan.clone());
        if let Err(error) = persist_operation_plans(&plans) {
            plans.remove(&plan.id.to_string());
            return Err(error);
        }
        audit_operation(
            &plan,
            "planned",
            &serde_json::json!({"rationale":&plan.rationale,"args":&plan.args}),
        );
        Ok(json)
    });
    match caught {
        Ok(Ok(value)) => result(0, value),
        Ok(Err(error)) => error_result(error),
        Err(_) => error_result("generic operation plan creation failed unexpectedly".into()),
    }
}

/// Approves only the stored plan identified by its exact id and hash.
pub unsafe fn mikomai_operation_plan_approve(
    id: *const c_char,
    hash: *const c_char,
) -> MikomaiResult {
    if id.is_null() || hash.is_null() {
        return error_result("operation plan id and hash must not be null".into());
    }
    let caught = std::panic::catch_unwind(|| {
        let id = CStr::from_ptr(id)
            .to_str()
            .map_err(|e| e.to_string())?
            .to_owned();
        let hash = CStr::from_ptr(hash)
            .to_str()
            .map_err(|e| e.to_string())?
            .to_owned();
        let plans_owner = operation_plans()?;
        let mut plans = plans_owner
            .lock()
            .map_err(|_| "operation plan state is unavailable".to_string())?;
        let previous = plans
            .get(&id)
            .cloned()
            .ok_or_else(|| "operation plan was not found".to_string())?;
        let (output, audit_plan) = {
            let plan = plans
                .get_mut(&id)
                .ok_or_else(|| "operation plan was not found".to_string())?;
            OperationGate::approve(plan, &hash)?;
            (
                serde_json::to_string(plan).map_err(|e| e.to_string())?,
                plan.clone(),
            )
        };
        if let Err(error) = persist_operation_plans(&plans) {
            plans.insert(id, previous);
            return Err(error);
        }
        audit_operation(
            &audit_plan,
            "approved",
            &serde_json::json!({"plan_hash":audit_plan.plan_hash}),
        );
        Ok(output)
    });
    match caught {
        Ok(Ok(v)) => result(0, v),
        Ok(Err(e)) => error_result(e),
        Err(_) => error_result("operation approval failed unexpectedly".into()),
    }
}

/// Reads a stored plan by id without accepting caller-provided plan contents.
pub unsafe fn mikomai_operation_plan_get(id: *const c_char) -> MikomaiResult {
    if id.is_null() {
        return error_result("operation plan id must not be null".into());
    }
    let caught = std::panic::catch_unwind(|| {
        let id = CStr::from_ptr(id)
            .to_str()
            .map_err(|e| e.to_string())?
            .to_owned();
        let plans_owner = operation_plans()?;
        let plans = plans_owner
            .lock()
            .map_err(|_| "operation plan state is unavailable".to_string())?;
        let plan = plans
            .get(&id)
            .ok_or_else(|| "operation plan was not found".to_string())?;
        serde_json::to_string(plan).map_err(|e| e.to_string())
    });
    match caught {
        Ok(Ok(v)) => result(0, v),
        Ok(Err(e)) => error_result(e),
        Err(_) => error_result("operation plan lookup failed unexpectedly".into()),
    }
}

/// Claims an approved plan once before the native runner begins dry-run.
pub unsafe fn mikomai_operation_plan_begin(
    id: *const c_char,
    hash: *const c_char,
) -> MikomaiResult {
    if id.is_null() || hash.is_null() {
        return error_result("operation plan id and hash must not be null".into());
    }
    let caught = std::panic::catch_unwind(|| {
        let id = CStr::from_ptr(id)
            .to_str()
            .map_err(|e| e.to_string())?
            .to_owned();
        let hash = CStr::from_ptr(hash)
            .to_str()
            .map_err(|e| e.to_string())?
            .to_owned();
        let plans_owner = operation_plans()?;
        let mut plans = plans_owner
            .lock()
            .map_err(|_| "operation plan state is unavailable".to_string())?;
        let previous = plans
            .get(&id)
            .cloned()
            .ok_or_else(|| "operation plan was not found".to_string())?;
        let (output, audit_plan) = {
            let plan = plans
                .get_mut(&id)
                .ok_or_else(|| "operation plan was not found".to_string())?;
            OperationGate::begin_execution(plan, &hash)?;
            (
                serde_json::to_string(plan).map_err(|e| e.to_string())?,
                plan.clone(),
            )
        };
        if let Err(error) = persist_operation_plans(&plans) {
            plans.insert(id, previous);
            return Err(error);
        }
        audit_operation(
            &audit_plan,
            "started",
            &serde_json::json!({"plan_hash":audit_plan.plan_hash}),
        );
        Ok(output)
    });
    match caught {
        Ok(Ok(v)) => result(0, v),
        Ok(Err(e)) => error_result(e),
        Err(_) => error_result("operation execution claim failed unexpectedly".into()),
    }
}

/// Records completion only for a plan previously claimed for execution.
pub unsafe fn mikomai_operation_plan_finish(id: *const c_char, succeeded: i32) -> MikomaiResult {
    if id.is_null() {
        return error_result("operation plan id must not be null".into());
    }
    let caught = std::panic::catch_unwind(|| {
        let id = CStr::from_ptr(id)
            .to_str()
            .map_err(|e| e.to_string())?
            .to_owned();
        let plans_owner = operation_plans()?;
        let mut plans = plans_owner
            .lock()
            .map_err(|_| "operation plan state is unavailable".to_string())?;
        let previous = plans
            .get(&id)
            .cloned()
            .ok_or_else(|| "operation plan was not found".to_string())?;
        let (output, audit_plan) = {
            let plan = plans
                .get_mut(&id)
                .ok_or_else(|| "operation plan was not found".to_string())?;
            OperationGate::finish_execution(plan, succeeded != 0)?;
            (
                serde_json::to_string(plan).map_err(|e| e.to_string())?,
                plan.clone(),
            )
        };
        if let Err(error) = persist_operation_plans(&plans) {
            plans.insert(id, previous);
            return Err(error);
        }
        audit_operation(
            &audit_plan,
            if succeeded != 0 { "success" } else { "failed" },
            &serde_json::json!({"plan_hash":audit_plan.plan_hash}),
        );
        Ok(output)
    });
    match caught {
        Ok(Ok(v)) => result(0, v),
        Ok(Err(e)) => error_result(e),
        Err(_) => error_result("operation completion update failed unexpectedly".into()),
    }
}

/// Synchronous compatibility entry point. The operation itself always runs on
/// the application runtime; native UI callers should use the async entry point.
pub unsafe fn mikomai_operation_execute_approved(
    id: *const c_char,
    hash: *const c_char,
    credentials_json: *const c_char,
) -> MikomaiResult {
    let caught = std::panic::catch_unwind(|| {
        let (id, hash, credentials) = owned_operation_inputs(id, hash, credentials_json)?;
        let (sender, receiver) = std::sync::mpsc::sync_channel(1);
        operation_worker::submit(
            execute_approved_operation(id, hash, credentials),
            move |output| {
                let _ = sender.send(output);
            },
        )?;
        receiver
            .recv()
            .map_err(|_| "operation worker disconnected".to_string())?
    });
    operation_execution_result(caught)
}

pub type MikomaiOperationCompletionCallback =
    unsafe extern "C" fn(status: i32, output: *const c_char, context: *mut std::ffi::c_void);

/// Copies inputs, queues execution, and returns without waiting for network I/O.
/// On successful submission the callback fires exactly once on the worker. Its
/// output pointer is borrowed for the duration of the callback. On submission
/// failure no callback fires, so the caller retains ownership of its context.
pub unsafe fn mikomai_operation_execute_approved_async(
    id: *const c_char,
    hash: *const c_char,
    credentials_json: *const c_char,
    callback: Option<MikomaiOperationCompletionCallback>,
    context: *mut std::ffi::c_void,
) -> MikomaiResult {
    let caught = std::panic::catch_unwind(|| {
        let callback =
            callback.ok_or_else(|| "operation completion callback is required".to_string())?;
        let (id, hash, credentials) = owned_operation_inputs(id, hash, credentials_json)?;
        let context = context as usize;
        operation_worker::submit(
            execute_approved_operation(id, hash, credentials),
            move |output| {
                let response = match output {
                    Ok(text) => result(0, text),
                    Err(error) => error_result(error),
                };
                callback(
                    response.status,
                    response.message,
                    context as *mut std::ffi::c_void,
                );
                mikomai_result_free(response);
            },
        )?;
        Ok("approved operation queued".to_string())
    });
    operation_execution_result(caught)
}

unsafe fn owned_operation_inputs(
    id: *const c_char,
    hash: *const c_char,
    credentials: *const c_char,
) -> Result<(String, String, String), String> {
    if id.is_null() || hash.is_null() || credentials.is_null() {
        return Err("operation id, hash, and credential payload are required".into());
    }
    Ok((
        CStr::from_ptr(id)
            .to_str()
            .map_err(|e| e.to_string())?
            .to_owned(),
        CStr::from_ptr(hash)
            .to_str()
            .map_err(|e| e.to_string())?
            .to_owned(),
        CStr::from_ptr(credentials)
            .to_str()
            .map_err(|e| e.to_string())?
            .to_owned(),
    ))
}

fn operation_execution_result(
    caught: std::thread::Result<Result<String, String>>,
) -> MikomaiResult {
    match caught {
        Ok(Ok(output)) => result(0, output),
        Ok(Err(error)) => error_result(error),
        Err(_) => error_result("approved operation failed unexpectedly".into()),
    }
}

// Authorization and the persisted execution claim stay in this common path so
// async and legacy callers cannot bypass the gate or execute the same plan twice.
pub(super) async fn execute_approved_operation(
    id: String,
    hash: String,
    credentials_json: String,
) -> Result<String, String> {
    let credentials: serde_json::Value = serde_json::from_str(&credentials_json)
        .map_err(|e| format!("invalid ephemeral credential payload: {e}"))?;
    let plan = {
        let plans_owner = operation_plans()?;
        let plans = plans_owner
            .lock()
            .map_err(|_| "operation plan state is unavailable".to_string())?;
        let plan = plans
            .get(&id)
            .cloned()
            .ok_or_else(|| "operation plan was not found".to_string())?;
        if plan.tool_id == "network_config" {
            return Err(
                "network_config must use the native dry-run/config/post-verify execution flow"
                    .into(),
            );
        }
        if plan.status != mikomai_core::OperationStatus::Executing {
            return Err("approved operation has not been claimed for execution".into());
        }
        OperationGate::authorize(&plan, Some(&hash))?;
        let claims_owner = generic_execution_claims()?;
        let mut claims = claims_owner
            .lock()
            .map_err(|_| "operation execution state is unavailable".to_string())?;
        if !claims.insert(id.clone()) {
            return Err("approved operation has already been executed or claimed".into());
        }
        if let Err(error) = persist_generic_execution_claims(&claims) {
            claims.remove(&id);
            return Err(error);
        }
        plan
    };
    let snapshot = plan
        .args
        .get("deviceSnapshot")
        .ok_or_else(|| "operation plan has no registered device snapshot".to_string())?;
    let args = &plan.args;
    let output = if plan.tool_id == "network_send_console_message" {
        let port_path = args
            .get("port")
            .or_else(|| args.get("port_path"))
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| "approved plan has no serial port".to_string())?;
        let message = args
            .get("message")
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| "approved plan has no console message".to_string())?;
        let request = mikomai_adapters::transfer::SerialConsoleRequest {
            port_path: port_path.to_string(),
            message: message.to_string(),
            baud_rate: args
                .get("baud_rate")
                .or_else(|| args.get("baudRate"))
                .and_then(serde_json::Value::as_u64)
                .and_then(|value| u32::try_from(value).ok()),
            timeout_ms: args
                .get("timeout_ms")
                .or_else(|| args.get("timeoutMs"))
                .and_then(serde_json::Value::as_u64),
        };
        let result = tokio::task::spawn_blocking(move || {
            mikomai_adapters::transfer::send_serial_console(request)
        })
        .await
        .map_err(|_| "serial worker failed unexpectedly".to_string())??;
        serde_json::to_string(&result).map_err(|e| e.to_string())?
    } else {
        use mikomai_adapters::transfer::{TransferDirection, TransferProtocol, TransferRequest};
        let protocol = if plan.tool_id.starts_with("network_ftp_") {
            TransferProtocol::Ftp
        } else {
            TransferProtocol::Tftp
        };
        let direction = if plan.tool_id.ends_with("_upload") {
            TransferDirection::Upload
        } else {
            TransferDirection::Download
        };
        let host = snapshot
            .get("host")
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| "registered host is missing from the operation snapshot".to_string())?
            .to_string();
        let remote_path = args
            .get("remote_path")
            .or_else(|| args.get("remote_file"))
            .or_else(|| args.get("remotePath"))
            .or_else(|| args.get("filename"))
            .or_else(|| args.get("file_name"))
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned)
            .unwrap_or_else(|| {
                if direction == TransferDirection::Upload {
                    "upload.txt".to_string()
                } else {
                    "download.bin".to_string()
                }
            });
        let local_path = args
            .get("local_path")
            .or_else(|| args.get("local_file"))
            .or_else(|| args.get("localPath"))
            .or_else(|| args.get("path"))
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned)
            .unwrap_or_else(|| {
                let base = std::env::var_os("HOME")
                    .map(std::path::PathBuf::from)
                    .unwrap_or_else(std::env::temp_dir);
                base.join("Library/Application Support/MikomaiDesktopMac/artifacts")
                    .join(format!(
                        "{}-{}",
                        id,
                        std::path::Path::new(&remote_path)
                            .file_name()
                            .and_then(|name| name.to_str())
                            .unwrap_or("download.bin")
                    ))
                    .to_string_lossy()
                    .into_owned()
            });
        let content = if let Some(digest) = args
            .get("attachment_sha256")
            .and_then(serde_json::Value::as_str)
        {
            if direction != TransferDirection::Upload {
                return Err("添付ファイルはアップロードにのみ使用できます".into());
            }
            Some(attachment_upload::read_verified(&local_path, digest)?)
        } else {
            args.get("content")
                .and_then(serde_json::Value::as_str)
                .map(|text| text.as_bytes().to_vec())
        };
        let credentials = mikomai_adapters::portable_device::DeviceCredentials {
            username: snapshot
                .get("username")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("anonymous")
                .to_string(),
            password: credentials
                .get("password")
                .and_then(serde_json::Value::as_str)
                .map(|password| password.to_owned()),
            enable_password: None,
            private_key: None,
            passphrase: None,
        };
        let port = args
            .get("port")
            .and_then(serde_json::Value::as_u64)
            .and_then(|value| u16::try_from(value).ok())
            .unwrap_or(if protocol == TransferProtocol::Ftp {
                21
            } else {
                69
            });
        let request = TransferRequest {
            host,
            port,
            protocol,
            direction,
            username: (protocol == TransferProtocol::Ftp).then(|| credentials.username.clone()),
            password: (protocol == TransferProtocol::Ftp)
                .then(|| credentials.password.clone())
                .flatten(),
            remote_path,
            local_path,
            content,
            mode: args
                .get("mode")
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned),
            timeout_secs: args
                .get("timeout_secs")
                .or_else(|| args.get("timeoutSecs"))
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(if protocol == TransferProtocol::Ftp {
                    15
                } else {
                    3
                }),
        };
        let result = mikomai_adapters::transfer::execute_file_transfer(request).await?;
        serde_json::to_string(&result).map_err(|e| e.to_string())?
    };
    Ok(output)
}
