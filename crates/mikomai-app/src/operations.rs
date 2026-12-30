//! Operation plan approval, execution claims and approved writes.
use crate::attachment_upload;
use crate::audit::audit_operation_for;
use crate::device::strip_model_credentials;
use crate::error::{AppError, AppResult};
use mikomai_core::domain::{ChangePlanner, OperationGate, OperationPlan};
use std::collections::HashMap;
use std::sync::Mutex;

pub(super) fn operation_plans_for(
    service: &crate::MikomaiService,
) -> AppResult<std::sync::Arc<Mutex<HashMap<String, OperationPlan>>>> {
    service
        .operation_plans
        .get_or_init(|| {
            let value = service
                .load_document("operations")
                .map_err(String::from)?
                .unwrap_or(serde_json::json!({}));
            let plans: HashMap<String, OperationPlan> = serde_json::from_value(value)
                .map_err(|e| format!("invalid operation store: {e}"))?;
            Ok(std::sync::Arc::new(Mutex::new(plans)))
        })
        .as_ref()
        .cloned()
        .map_err(AppError::storage)
}

pub(super) fn generic_execution_claims_for(
    service: &crate::MikomaiService,
) -> AppResult<std::sync::Arc<Mutex<std::collections::HashSet<String>>>> {
    service
        .generic_execution_claims
        .get_or_init(|| {
            let value = service
                .load_document("claims")?
                .unwrap_or(serde_json::json!([]));
            serde_json::from_value(value)
                .map(|claims| std::sync::Arc::new(Mutex::new(claims)))
                .map_err(|e| AppError::internal(format!("invalid operation claims: {e}")))
        })
        .as_ref()
        .cloned()
        .map_err(Clone::clone)
}

fn persist_generic_execution_claims_for(
    service: &crate::MikomaiService,
    claims: &std::collections::HashSet<String>,
) -> crate::error::AppResult<()> {
    service
        .save_internal(
            "claims",
            &serde_json::to_value(claims)
                .map_err(|e| crate::error::AppError::internal(e.to_string()))?,
        )
        .map_err(crate::error::AppError::storage)
}

pub(super) fn persist_operation_plans_for(
    service: &crate::MikomaiService,
    plans: &HashMap<String, OperationPlan>,
) -> crate::error::AppResult<()> {
    let payload =
        serde_json::to_value(plans).map_err(|e| crate::error::AppError::internal(e.to_string()))?;
    service
        .run(
            service
                .graph()
                .map_err(crate::error::AppError::storage)?
                .save_operation_state(&payload),
        )
        .map_err(crate::error::AppError::internal)?
        .map_err(crate::error::AppError::storage)
}

pub(super) fn validate_native_config_command(command: &str) -> AppResult<()> {
    let trimmed = command.trim();
    if trimmed.is_empty() {
        return Err(AppError::internal("Config command cannot be empty"));
    }
    let disallowed = [
        ';', '|', '&', '$', '(', ')', '`', '>', '<', '\\', '\n', '\r', '"', '\'',
    ];
    for character in trimmed.chars() {
        if disallowed.contains(&character) {
            return Err(AppError::internal(format!(
                "Config command contains forbidden character: '{character}'"
            )));
        }
        if !character.is_alphanumeric()
            && ![
                ' ', '-', '_', '.', '/', ':', '?', '*', '[', ']', ',', '!', '#', '=', '+', '@',
            ]
            .contains(&character)
        {
            return Err(AppError::internal(format!(
                "Config command contains unsafe character: '{character}'"
            )));
        }
    }
    Ok(())
}

fn persist_new_plan(
    service: &std::sync::Arc<crate::MikomaiService>,
    plan: OperationPlan,
) -> AppResult<OperationPlan> {
    let plans_owner = operation_plans_for(service)?;
    let mut plans = plans_owner
        .lock()
        .map_err(|_| AppError::internal("operation plan state is unavailable"))?;
    plans.insert(plan.id.to_string(), plan.clone());
    if let Err(error) = persist_operation_plans_for(service, &plans) {
        plans.remove(&plan.id.to_string());
        return Err(error);
    }
    audit_operation_for(
        service,
        &plan,
        "planned",
        &serde_json::json!({"rationale":&plan.rationale,"args":&plan.args}),
    );
    Ok(plan)
}

pub(crate) fn config_commands(proposal: &str) -> AppResult<Vec<String>> {
    let commands: Vec<String> = proposal
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect();
    if commands.is_empty() {
        return Err(AppError::internal(
            "at least one non-empty configuration command is required",
        ));
    }
    for command in &commands {
        validate_native_config_command(command)?;
    }
    Ok(commands)
}

pub(crate) fn prepare_config_plan(
    service: &std::sync::Arc<crate::MikomaiService>,
    connection_id: &str,
    proposal: &str,
    rationale: &str,
) -> AppResult<OperationPlan> {
    let commands = config_commands(proposal)?;
    let connection = crate::native_execution::connection_for(service, connection_id)?;
    let snapshot = crate::native_execution::snapshot_for(service, &connection)?;
    let target = connection["name"]
        .as_str()
        .ok_or_else(|| AppError::invalid_input("device name missing"))?;
    create_config_plan(service, target, snapshot, commands, rationale)
}

pub(crate) fn create_config_plan(
    service: &std::sync::Arc<crate::MikomaiService>,
    target: &str,
    snapshot: serde_json::Value,
    commands: Vec<String>,
    rationale: &str,
) -> AppResult<OperationPlan> {
    if target.trim().is_empty() {
        return Err(AppError::internal("a registered target device is required"));
    }
    if commands.is_empty() {
        return Err(AppError::internal(
            "at least one non-empty configuration command is required",
        ));
    }
    for command in &commands {
        validate_native_config_command(command)?;
    }
    let ir_report = validate_commands_against_ir(service, &snapshot, &commands);
    let mut final_rationale = rationale.to_owned();
    if let Some(report) = ir_report {
        if !report.valid {
            return Err(AppError::internal(format!(
                "IR制約バリデーションにより変更計画をブロックしました:\n{}",
                report.markdown
            )));
        }
        if report.warnings > 0 {
            final_rationale = format!("{final_rationale}\n\n{}", report.markdown.trim_end());
        }
    }
    persist_new_plan(
        service,
        ChangePlanner::create(
            "network_config".into(),
            Some(target.into()),
            serde_json::json!({"deviceName":target,"deviceSnapshot":snapshot,"commands":commands}),
            final_rationale,
        )?,
    )
}

fn validate_commands_against_ir(
    service: &crate::MikomaiService,
    snapshot: &serde_json::Value,
    commands: &[String],
) -> Option<mikomai_core::port::IrValidationOutcome> {
    let device_type = snapshot
        .get("deviceType")
        .or_else(|| snapshot.get("device_type"))
        .and_then(serde_json::Value::as_str)?;
    let model = snapshot
        .get("model")
        .or_else(|| snapshot.get("name"))
        .and_then(serde_json::Value::as_str);

    let mut dirs = Vec::new();
    if let Some(docs_env) = std::env::var_os("MIKOMAI_DOCS_DIR") {
        let p = std::path::PathBuf::from(docs_env).join("openconfig");
        if p.is_dir() {
            dirs.push(p);
        }
    } else {
        let p = std::path::PathBuf::from("nw-docs/openconfig");
        if p.is_dir() {
            dirs.push(p);
        }
    }
    if let Some(k_env) = std::env::var_os("MIKOMAI_KNOWLEDGE_DIR") {
        let p = std::path::PathBuf::from(k_env).join("ingested");
        if p.is_dir() {
            dirs.push(p);
        }
    }
    if dirs.is_empty() {
        return None;
    }
    let refs: Vec<&std::path::Path> = dirs.iter().map(|p| p.as_path()).collect();
    let config_text = commands.join("\n");
    service
        .doc_ingest()
        .validate_commands_against_openconfig_dirs(&config_text, device_type, model, &refs)
}

/// The trusted device snapshot replaces any model-supplied identity or credential fields.
pub(crate) fn create_generic_plan(
    service: &std::sync::Arc<crate::MikomaiService>,
    target: &str,
    tool_id: &str,
    snapshot: serde_json::Value,
    mut args: serde_json::Value,
    rationale: &str,
) -> AppResult<OperationPlan> {
    if target.trim().is_empty() || rationale.trim().is_empty() {
        return Err(AppError::internal(
            "a registered target and rationale are required",
        ));
    }
    if !matches!(
        tool_id,
        "network_send_console_message"
            | "network_config"
            | "network_ftp_download"
            | "network_ftp_upload"
            | "network_tftp_download"
            | "network_tftp_upload"
    ) {
        return Err(AppError::internal(format!(
            "generic approval plan does not allow tool `{tool_id}`"
        )));
    }
    if args
        .as_object()
        .ok_or_else(|| AppError::invalid_input("operation arguments must be an object"))?
        .len()
        > 64
    {
        return Err(AppError::internal("operation arguments exceed the limit"));
    }
    strip_model_credentials(&mut args);
    let fields = args
        .as_object_mut()
        .ok_or_else(|| AppError::invalid_input("operation arguments must be an object"))?;
    fields.insert(
        "deviceName".into(),
        serde_json::Value::String(target.into()),
    );
    fields.insert("deviceSnapshot".into(), snapshot);
    persist_new_plan(
        service,
        ChangePlanner::create(tool_id.into(), Some(target.into()), args, rationale.into())?,
    )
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
    if !plans.is_object() {
        return Err(crate::error::AppError::storage("invalid operation store"));
    }
    let value = plans
        .get(&id)
        .ok_or_else(|| crate::error::AppError::not_found("operation plan not found"))?;
    serde_json::from_value(value.clone())
        .map_err(|e| crate::error::AppError::storage(format!("invalid operation plan: {e}")))
}

pub(crate) fn approve_plan_for(
    service: &std::sync::Arc<crate::MikomaiService>,
    id: &str,
    hash: &str,
) -> AppResult<()> {
    let id = validate_plan_id(id)?;
    let value = service.run(service.graph()?.approve_operation(&id, hash))??;
    let plan: OperationPlan =
        serde_json::from_value(value).map_err(|e| AppError::internal(e.to_string()))?;
    // Native execution still uses this service's cache; update only this plan.
    operation_plans_for(service)?
        .lock()
        .map_err(|_| AppError::internal("operation plan state is unavailable"))?
        .insert(id, plan.clone());
    audit_operation_for(
        service,
        &plan,
        "approved",
        &serde_json::json!({"plan_hash":plan.plan_hash}),
    );
    Ok(())
}

pub(crate) fn reject_plan_for(
    service: &std::sync::Arc<crate::MikomaiService>,
    id: &str,
    hash: &str,
) -> AppResult<()> {
    let id = validate_plan_id(id)?;
    let value = service.run(service.graph()?.reject_operation(&id, hash))??;
    let plan: OperationPlan =
        serde_json::from_value(value).map_err(|e| AppError::internal(e.to_string()))?;
    operation_plans_for(service)?
        .lock()
        .map_err(|_| AppError::internal("operation plan state is unavailable"))?
        .insert(id, plan.clone());
    audit_operation_for(
        service,
        &plan,
        "rejected",
        &serde_json::json!({"plan_hash":plan.plan_hash}),
    );
    Ok(())
}

// Authorization and the persisted execution claim are shared by native execution.
pub(super) async fn execute_approved_operation(
    service: std::sync::Arc<crate::MikomaiService>,
    id: String,
    hash: String,
    credentials_json: String,
) -> AppResult<String> {
    let credentials: serde_json::Value = serde_json::from_str(&credentials_json)
        .map_err(|e| AppError::internal(format!("invalid ephemeral credential payload: {e}")))?;
    let plan = {
        let plans_owner = operation_plans_for(&service)?;
        let plans = plans_owner
            .lock()
            .map_err(|_| AppError::internal("operation plan state is unavailable"))?;
        let plan = plans
            .get(&id)
            .cloned()
            .ok_or_else(|| AppError::invalid_input("operation plan was not found"))?;
        if plan.tool_id == "network_config" {
            return Err(AppError::invalid_state(
                "network_config must use the native dry-run/config/post-verify execution flow",
            ));
        }
        if plan.status != mikomai_core::OperationStatus::Executing {
            return Err(AppError::internal(
                "approved operation has not been claimed for execution",
            ));
        }
        OperationGate::authorize(&plan, Some(&hash))?;
        let claims_owner = generic_execution_claims_for(&service)?;
        let mut claims = claims_owner
            .lock()
            .map_err(|_| AppError::internal("operation execution state is unavailable"))?;
        if !claims.insert(id.clone()) {
            return Err(AppError::internal(
                "approved operation has already been executed or claimed",
            ));
        }
        if let Err(error) = persist_generic_execution_claims_for(&service, &claims) {
            claims.remove(&id);
            return Err(error);
        }
        plan
    };
    let snapshot = plan.args.get("deviceSnapshot").ok_or_else(|| {
        AppError::invalid_input("operation plan has no registered device snapshot")
    })?;
    let args = &plan.args;
    let output = if plan.tool_id == "network_send_console_message" {
        let port_path = args
            .get("port")
            .or_else(|| args.get("port_path"))
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| AppError::invalid_input("approved plan has no serial port"))?;
        let message = args
            .get("message")
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| AppError::invalid_input("approved plan has no console message"))?;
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
        .map_err(|_| AppError::internal("serial worker failed unexpectedly"))??;
        serde_json::to_string(&result).map_err(|e| AppError::internal(e.to_string()))?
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
            .ok_or_else(|| {
                AppError::invalid_input("registered host is missing from the operation snapshot")
            })?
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
                let base = crate::runtime_support::portable_app_data_dir()
                    .unwrap_or_else(|_| std::env::temp_dir().join("Mikomai"));
                base.join("artifacts")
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
                return Err(AppError::internal(
                    "添付ファイルはアップロードにのみ使用できます",
                ));
            }
            Some(attachment_upload::read_verified(&local_path, digest)?)
        } else {
            args.get("content")
                .and_then(serde_json::Value::as_str)
                .map(|text| text.as_bytes().to_vec())
        };
        let credentials = mikomai_adapters::device::DeviceCredentials {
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
        serde_json::to_string(&result).map_err(|e| AppError::internal(e.to_string()))?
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
            operation_plans_for(&second.service).unwrap();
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
    fn typed_creation_uses_registered_snapshot_and_journals_the_plan() {
        let engine = crate::api::test_engine();
        let connection_id = uuid::Uuid::new_v4().to_string();
        engine.service.save_document("connections", &serde_json::json!([{
            "id":connection_id, "name":"登録機器", "host":"192.0.2.10", "username":"admin", "deviceType":"furukawa_fitelnet", "connectionType":"SSH", "port":"22"
        }])).unwrap();
        let task = engine
            .submit(Command::CreateOperationPlan {
                connection_id: connection_id.clone(),
                proposal: " hostname fixture \n\n interface GigaEthernet 1/4 ".into(),
                rationale: "作業計画".into(),
            })
            .unwrap();
        assert_eq!(wait(&engine, &task), TaskState::Completed);
        let snapshot = engine.query(&task).unwrap();
        let request = snapshot
            .events
            .iter()
            .find_map(|event| match &event.payload {
                crate::event_payload::TaskEventPayload::Approval { request } => Some(request),
                _ => None,
            })
            .expect("typed operation plan event");
        let plan = stored_plan(&engine.service, &request.id).unwrap();
        assert_eq!(plan.status, mikomai_core::OperationStatus::Pending);
        assert_eq!(plan.plan_hash, request.plan_hash);
        assert_eq!(
            plan.args["commands"],
            serde_json::json!(["hostname fixture", "interface GigaEthernet 1/4"])
        );
        assert_eq!(plan.args["deviceSnapshot"]["id"], connection_id);
        assert_eq!(plan.args["deviceSnapshot"]["host"], "192.0.2.10");
        assert!(plan.args["deviceSnapshot"]["credentialsFingerprint"].is_string());
        assert_eq!(plan.target.as_deref(), Some("登録機器"));
        let approval = engine
            .submit(Command::ApproveOperation {
                plan_id: plan.id.to_string(),
                plan_hash: plan.plan_hash,
            })
            .unwrap();
        assert_eq!(wait(&engine, &approval), TaskState::Completed);
        for proposal in [
            " \n ",
            "hostname fixture; reload",
            "hostname fixture | show config",
        ] {
            assert_eq!(
                engine
                    .submit(Command::CreateOperationPlan {
                        connection_id: connection_id.clone(),
                        proposal: proposal.into(),
                        rationale: "reason".into()
                    })
                    .unwrap_err()
                    .code,
                crate::error::ErrorCode::InvalidInput
            );
        }
        let missing = engine
            .submit(Command::CreateOperationPlan {
                connection_id: uuid::Uuid::new_v4().to_string(),
                proposal: "hostname fixture".into(),
                rationale: "reason".into(),
            })
            .unwrap();
        assert_eq!(wait(&engine, &missing), TaskState::Failed);
        assert_eq!(
            engine
                .service
                .load_document("operations")
                .unwrap()
                .unwrap()
                .as_object()
                .unwrap()
                .len(),
            1
        );
    }
    #[test]
    fn generic_creation_keeps_trusted_snapshot_and_removes_model_credentials() {
        let engine = crate::api::test_engine();
        engine.with_scope(|| {
            let trusted = serde_json::json!({"id":"trusted", "host":"192.0.2.10", "username":"registered-admin"});
            let plan = create_generic_plan(&engine.service, "registered-device", "network_ftp_upload", trusted.clone(), serde_json::json!({"deviceName":"fake", "deviceSnapshot":{"id":"fake","password":"secret"}, "password":"secret", "nested":{"token":"secret","remote_path":"file.txt"}}), "理由").unwrap();
            assert_eq!(plan.args["deviceSnapshot"], trusted);
            assert_eq!(plan.args["deviceName"], "registered-device");
            assert!(plan.args.get("password").is_none());
            assert!(plan.args["nested"].get("token").is_none());
            assert_eq!(plan.args["nested"]["remote_path"], "file.txt");
            assert!(create_generic_plan(&engine.service, "registered-device", "unregistered_tool", trusted, serde_json::json!({}), "理由").is_err());
        });
    }
    #[test]
    fn native_proposal_resolves_trusted_device_and_rejects_invalid_requests() {
        use mikomai_core::port::OperationProposalPort;
        let engine = crate::api::test_engine();
        let id = uuid::Uuid::new_v4().to_string();
        engine.service.save_document("connections", &serde_json::json!([{"id":id,"name":"registered-device","host":"192.0.2.10","username":"admin","deviceType":"furukawa_fitelnet","connectionType":"SSH","port":"22"}])).unwrap();
        engine.with_scope(|| {
                let proposal = crate::operation_proposal::NativeOperationProposal {
                    service: engine.service.clone(),
                };
                let args = serde_json::json!({"deviceSnapshot":{"id":"fake"},"password":"secret","remote_path":"file.txt"});
                let plan = mikomai_core::block_on(proposal.propose(&id, "network_ftp_upload", &args, "reason")).unwrap();
                assert_eq!(plan.args["deviceSnapshot"]["id"], id);
                assert_eq!(plan.args["deviceSnapshot"]["host"], "192.0.2.10");
                assert!(plan.args.get("password").is_none());
                assert_eq!(stored_plan(&engine.service, &plan.id.to_string()).unwrap().plan_hash, plan.plan_hash);
                assert!(mikomai_core::block_on(proposal.propose("missing-device", "network_ftp_upload", &args, "reason")).is_err());
                assert!(mikomai_core::block_on(proposal.propose(&id, "invalid-tool", &args, "reason")).is_err());
                // A proposal is a record, without the former 256KiB callback buffer ceiling.
                let rationale = "日本語の理由".repeat(20_000);
                let large = mikomai_core::block_on(proposal.propose(&id, "network_ftp_upload", &args, &rationale)).unwrap();
                assert!(serde_json::to_vec(&large).unwrap().len() > 256*1024);
                assert_eq!(stored_plan(&engine.service, &large.id.to_string()).unwrap().rationale, rationale);
                assert_eq!(large.status, mikomai_core::OperationStatus::Pending);
            });
    }

    #[test]
    fn reject_operation_persists_status_and_blocks_subsequent_approval() {
        let engine = crate::api::test_engine();
        let connection_id = uuid::Uuid::new_v4().to_string();
        engine.service.save_document("connections", &serde_json::json!([{
            "id":connection_id, "name":"登録機器", "host":"192.0.2.10", "username":"admin", "deviceType":"furukawa_fitelnet", "connectionType":"SSH", "port":"22"
        }])).unwrap();
        let task = engine
            .submit(Command::CreateOperationPlan {
                connection_id,
                proposal: "description uplink #1\nsnmp-server contact ops@example.com\n!".into(),
                rationale: "却下テスト".into(),
            })
            .unwrap();
        assert_eq!(wait(&engine, &task), TaskState::Completed);
        let request = engine
            .query(&task)
            .unwrap()
            .events
            .into_iter()
            .find_map(|event| match event.payload {
                crate::event_payload::TaskEventPayload::Approval { request } => Some(request),
                _ => None,
            })
            .unwrap();
        let wrong = engine
            .submit(Command::RejectOperation {
                plan_id: request.id.clone(),
                plan_hash: "0".repeat(64),
            })
            .unwrap();
        assert_eq!(wait(&engine, &wrong), TaskState::Failed);
        assert_eq!(
            status(&engine, &request.id),
            mikomai_core::OperationStatus::Pending
        );
        let reject = engine
            .submit(Command::RejectOperation {
                plan_id: request.id.clone(),
                plan_hash: request.plan_hash.clone(),
            })
            .unwrap();
        assert_eq!(wait(&engine, &reject), TaskState::Completed);
        assert_eq!(
            status(&engine, &request.id),
            mikomai_core::OperationStatus::Rejected
        );
        let approvals = engine.service.load_document("approvals").unwrap().unwrap();
        assert_eq!(approvals[&request.id]["status"], "rejected");
        let approve_after_reject = engine
            .submit(Command::ApproveOperation {
                plan_id: request.id,
                plan_hash: request.plan_hash,
            })
            .unwrap();
        assert_eq!(wait(&engine, &approve_after_reject), TaskState::Failed);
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
