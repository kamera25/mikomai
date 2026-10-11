//! Operation plan approval, execution claims and approved writes.
use crate::attachment_upload;
use crate::audit::audit_operation;
use crate::bridge::{error_result, result, MikomaiResult};
use crate::device::strip_model_credentials;
use crate::service::shared_service;
use mikomai_core::domain::{ChangePlanner, OperationGate, OperationPlan};
use std::collections::HashMap;
use std::ffi::{c_char, CStr};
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

fn persist_generic_execution_claims(
    claims: &std::collections::HashSet<String>,
) -> Result<(), String> {
    shared_service().save_internal(
        "claims",
        &serde_json::to_value(claims).map_err(|e| e.to_string())?,
    )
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

pub(crate) fn validate_plan_id(id: &str) -> Result<String, crate::error::AppError> {
    uuid::Uuid::parse_str(id)
        .map(|id| id.to_string())
        .map_err(|_| {
            crate::error::AppError::new(
                crate::error::ErrorCode::InvalidInput,
                false,
                "invalid operation plan id",
            )
        })
}

/// Always read the canonical store; another service may have approved or claimed the plan.
pub(crate) fn stored_plan(
    service: &crate::MikomaiService,
    id: &str,
) -> Result<OperationPlan, crate::error::AppError> {
    let id = validate_plan_id(id)?;
    let plans = service
        .load_document("operations")
        .map_err(crate::error::AppError::storage)?
        .unwrap_or(serde_json::json!({}));
    let value = plans
        .get(&id)
        .ok_or_else(|| crate::error::AppError::not_found("operation plan not found"))?;
    serde_json::from_value(value.clone())
        .map_err(|e| crate::error::AppError::storage(format!("invalid operation plan: {e}")))
}

pub(crate) fn approve_plan(id: &str, hash: &str) -> Result<(), String> {
    let id = validate_plan_id(id)?;
    let service = shared_service();
    let value = service.run(service.graph()?.approve_operation(&id, hash))??;
    let plan: OperationPlan = serde_json::from_value(value).map_err(|e| e.to_string())?;
    // Native execution still uses this service's cache; update only this plan.
    operation_plans()?
        .lock()
        .map_err(|_| "operation plan state is unavailable")?
        .insert(id, plan.clone());
    audit_operation(
        &plan,
        "approved",
        &serde_json::json!({"plan_hash":plan.plan_hash}),
    );
    Ok(())
}

// Authorization and the persisted execution claim are shared by native execution.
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

#[cfg(test)]
mod typed_plan_tests {
    use super::*;
    use crate::{
        api::{Command, Engine, TaskState},
        queries::{Query, QueryResponse},
    };
    use std::sync::Arc;

    fn fixture() -> OperationPlan {
        ChangePlanner::create("network_config".into(), Some("契約機器".into()),
            serde_json::json!({"deviceName":"契約機器","commands":["hostname fixture"],"deviceSnapshot": {
                "id":"device-contract", "name":"契約機器", "host":"192.0.2.1", "username":"admin", "deviceType":"fitelnet", "connectionType":"SSH", "port":"22", "credentialsFingerprint":"fixture-fingerprint"
            }}), "契約用の変更計画".into()).unwrap()
    }
    fn wait(engine: &Engine, id: &str) -> TaskState {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        loop {
            let state = engine.query(id).unwrap().state;
            if state.is_terminal() {
                return state;
            }
            assert!(std::time::Instant::now() < deadline, "approval timed out");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }
    fn status(engine: &Engine, id: &str) -> mikomai_core::OperationStatus {
        match engine
            .query_request(Query::OperationPlan { plan_id: id.into() })
            .unwrap()
        {
            QueryResponse::OperationPlan { record } => record.status,
            _ => panic!("unexpected query response"),
        }
    }
    #[test]
    fn approval_checks_canonical_state_and_queries_bypass_stale_cache() {
        let root = std::env::temp_dir().join(format!("mikomai-test-plan-{}", uuid::Uuid::new_v4()));
        let first = Arc::new(Engine::new(Arc::new(crate::MikomaiService::at(
            root.clone(),
        ))));
        let plan = fixture();
        let id = plan.id.to_string();
        let hash = plan.plan_hash.clone();
        first
            .service
            .run(
                first
                    .service
                    .graph()
                    .unwrap()
                    .save_operation_state(&serde_json::json!({id.clone():plan})),
            )
            .unwrap()
            .unwrap();
        let second = Arc::new(Engine::new(Arc::new(crate::MikomaiService::at(root))));
        second.with_scope(|| {
            operation_plans().unwrap();
        });
        let wrong = first
            .submit(Command::ApproveOperation {
                plan_id: id.clone(),
                plan_hash: "0".repeat(64),
            })
            .unwrap();
        assert_eq!(wait(&first, &wrong), TaskState::Failed);
        assert_eq!(status(&second, &id), mikomai_core::OperationStatus::Pending);
        let approval = first
            .submit(Command::ApproveOperation {
                plan_id: id.clone(),
                plan_hash: hash.clone(),
            })
            .unwrap();
        assert_eq!(wait(&first, &approval), TaskState::Completed);
        assert_eq!(
            status(&second, &id),
            mikomai_core::OperationStatus::Approved
        );
        second
            .service
            .run(second.service.graph().unwrap().claim_operation(&id, &hash))
            .unwrap()
            .unwrap();
        let duplicate = first
            .submit(Command::ApproveOperation {
                plan_id: id.clone(),
                plan_hash: hash,
            })
            .unwrap();
        assert_eq!(wait(&first, &duplicate), TaskState::Failed);
        assert_eq!(
            status(&first, &id),
            mikomai_core::OperationStatus::Executing
        );
        let approvals = first.service.load_document("approvals").unwrap().unwrap();
        assert_eq!(approvals[&id]["status"], "executing");
        for (id, expected) in [
            ("bad-id".into(), crate::error::ErrorCode::InvalidInput),
            (
                uuid::Uuid::new_v4().to_string(),
                crate::error::ErrorCode::NotFound,
            ),
        ] {
            assert_eq!(
                first
                    .query_request(Query::OperationPlan { plan_id: id })
                    .err()
                    .unwrap()
                    .code,
                expected
            );
        }
        assert_eq!(
            first
                .submit(Command::ApproveOperation {
                    plan_id: "bad-id".into(),
                    plan_hash: "0".repeat(64)
                })
                .unwrap_err()
                .code,
            crate::error::ErrorCode::InvalidInput
        );
        assert_eq!(
            first
                .submit(Command::ApproveOperation {
                    plan_id: plan.id.to_string(),
                    plan_hash: "bad-hash".into()
                })
                .unwrap_err()
                .code,
            crate::error::ErrorCode::InvalidInput
        );
    }
    #[test]
    #[ignore = "explicit isolated foreign-language contract fixture"]
    fn seed_foreign_operation_contract() {
        let root = std::path::PathBuf::from(
            std::env::var("MIKOMAI_TEST_OPERATION_PATH").expect("fixture path required"),
        );
        assert!(root.to_string_lossy().contains("mikomai-test-"));
        let service = crate::MikomaiService::at(root);
        let plan = fixture();
        println!("operation-fixture {} {}", plan.id, plan.plan_hash);
        service
            .run(
                service
                    .graph()
                    .unwrap()
                    .save_operation_state(&serde_json::json!({plan.id.to_string():plan})),
            )
            .unwrap()
            .unwrap();
    }
}
