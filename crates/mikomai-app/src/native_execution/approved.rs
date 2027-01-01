use super::commands::show_config;
use super::{device_locked, snapshot_for};
use crate::error::{AppError, AppResult};
use crate::worker_port::WorkerResult;
use mikomai_core::{domain::OperationGate, OperationStatus};
use serde_json::{json, Value};
use tokio::sync::watch;

/// Publish an execution claim only after the canonical store accepts it.
pub(super) fn claim_operation(
    plans: &mut std::collections::HashMap<String, mikomai_core::OperationPlan>,
    id: &str,
    hash: &str,
    persist: impl FnOnce(
        &std::collections::HashMap<String, mikomai_core::OperationPlan>,
    ) -> AppResult<()>,
) -> AppResult<()> {
    let mut candidate = plans.clone();
    OperationGate::begin_execution(
        candidate
            .get_mut(id)
            .ok_or_else(|| AppError::invalid_input("plan missing"))?,
        hash,
    )?;
    persist(&candidate)?;
    *plans = candidate;
    Ok(())
}

pub fn execute_approved_with_cancel(
    service: std::sync::Arc<crate::MikomaiService>,
    id: &str,
    hash: &str,
    mut cancel: watch::Receiver<bool>,
) -> AppResult<crate::operation_result::OperationExecutionRecord> {
    if *cancel.borrow() {
        return Err(AppError::internal("cancelled"));
    }
    let canonical_id = crate::operations::validate_plan_id(id)?;
    let id = canonical_id.as_str();
    let plan = crate::operations::stored_plan(&service, id)?;
    crate::operations::operation_plans_for(&service)?
        .lock()
        .map_err(|_| AppError::internal("operation state unavailable"))?
        .insert(id.to_owned(), plan.clone());
    if plan.status != OperationStatus::Approved {
        return Err(AppError::internal(
            "operation requires an unclaimed approval",
        ));
    }
    // Exact hash authorization happens before acquiring the device or changing status.
    if plan.plan_hash != hash {
        return Err(AppError::internal("approval hash mismatch"));
    }
    let approved = &plan.args["deviceSnapshot"];
    let connection = super::connection_for(
        &service,
        approved["id"]
            .as_str()
            .ok_or_else(|| AppError::invalid_input("device ID missing"))?,
    )?;
    let current = super::snapshot_for(&service, &connection)?;
    for key in [
        "id",
        "name",
        "host",
        "username",
        "deviceType",
        "connectionType",
        "port",
        "credentialsFingerprint",
    ] {
        if current[key] != approved[key] {
            return Err(AppError::internal(
                "device metadata or credentials changed; create a new plan",
            ));
        }
    }
    let connection_type = connection["connectionType"].as_str().unwrap_or("SSH");
    let serial = connection_type.eq_ignore_ascii_case("console")
        || connection_type.eq_ignore_ascii_case("serial");
    let key = if serial {
        let host = crate::native_execution::resolve_serial_host(
            &service,
            connection["host"].as_str().unwrap_or(""),
        )?;
        format!("serial:{host}")
    } else {
        format!(
            "device:{}",
            uuid::Uuid::parse_str(
                connection["id"]
                    .as_str()
                    .ok_or_else(|| AppError::invalid_input("device ID missing"))?
            )
            .map_err(|_| AppError::internal("invalid device ID"))?
        )
    };
    let engine = crate::api::TaskContext::current()
        .ok_or_else(|| AppError::invalid_state("task context missing"))?
        .engine;
    let locks = service.device_locks.get_or_init(Default::default).clone();
    let _lease = if let Some(task_id) = crate::api::current_task_id() {
        service.run(engine.wait_device(&task_id, &key, true, serial, &mut cancel))??
    } else {
        service.run(locks.acquire(
            &key,
            true,
            serial,
            false,
            crate::runtime_support::portable_app_data_dir()?.join("locks"),
            &mut cancel,
        ))??
    };
    let _permit = service.run(engine.scheduler.acquire(&mut cancel))??;
    let refreshed = crate::native_execution::connection_for(
        &service,
        approved["id"]
            .as_str()
            .ok_or_else(|| AppError::invalid_input("approved device ID missing"))?,
    )?;
    let refreshed_snapshot = snapshot_for(&service, &refreshed)?;
    for key in [
        "id",
        "name",
        "host",
        "username",
        "deviceType",
        "connectionType",
        "port",
        "credentialsFingerprint",
    ] {
        if refreshed_snapshot[key] != approved[key] {
            return Err(AppError::invalid_state(
                "device metadata or credentials changed while waiting; nothing sent",
            ));
        }
    }
    let connection = refreshed;
    if plan.tool_id == "network_config" {
        for command in plan.args["commands"]
            .as_array()
            .ok_or_else(|| AppError::invalid_input("commands missing"))?
        {
            crate::operations::validate_native_config_command(
                command
                    .as_str()
                    .ok_or_else(|| AppError::invalid_input("invalid command"))?,
            )?;
        }
    }
    // A failed preflight/read cannot claim or send a configuration change.
    let before = if plan.tool_id == "network_config" {
        let result = service.run(device_locked(
            &service,
            &connection,
            "show",
            json!([show_config(&connection)]),
            60.,
            cancel.clone(),
        ))??;
        if result.status != "completed" {
            return Err(AppError::internal(
                "pre-change configuration could not be read; nothing sent",
            ));
        }
        result.payload["output"].as_str().unwrap_or("").to_owned()
    } else {
        String::new()
    };
    {
        let plans_owner = crate::operations::operation_plans_for(&service)?;
        let mut plans = plans_owner
            .lock()
            .map_err(|_| AppError::internal("operation state unavailable"))?;
        claim_operation(&mut plans, id, hash, |_| {
            service.run(service.graph()?.claim_operation(id, hash))??;
            Ok(())
        })?;
        crate::audit::CanonicalAudit::for_service(service.clone()).append(
            &mikomai_core::audit::record(
                plan.tool_id.clone(),
                plan.target.clone(),
                plan.operation_class,
                "started",
                &json!({"plan_hash":hash}),
            ),
        )?;
    }
    let mut outcome = if plan.tool_id == "network_config" {
        for command in plan.args["commands"]
            .as_array()
            .ok_or_else(|| AppError::invalid_input("commands missing"))?
        {
            crate::operations::validate_native_config_command(
                command
                    .as_str()
                    .ok_or_else(|| AppError::invalid_input("invalid command"))?,
            )?;
        }
        service
            .run(device_locked(
                &service,
                &connection,
                "config",
                plan.args["commands"].clone(),
                120.,
                cancel.clone(),
            ))
            .and_then(|result| result)
    } else {
        let secrets = service.secrets().load_device(
            connection["id"]
                .as_str()
                .ok_or_else(|| AppError::invalid_input("device ID missing"))?,
        )?;
        let secrets_json = zeroize::Zeroizing::new(secrets.to_zeroized_json_string());
        drop(secrets);
        service
            .run(crate::operations::execute_approved_operation(
                service.clone(),
                id.into(),
                hash.into(),
                secrets_json.to_string(),
            ))?
            .map(|output| WorkerResult {
                status: "completed".into(),
                payload: json!({"output":output}),
            })
    };
    if plan.tool_id == "network_config" {
        if let Ok(result) = &mut outcome {
            if result.status == "completed" {
                let output = result.payload["output"].as_str().unwrap_or("").to_owned();
                let rejected = is_config_output_rejected(&output);
                let after = service
                    .run(device_locked(
                        &service,
                        &connection,
                        "show",
                        json!([show_config(&connection)]),
                        60.,
                        cancel.clone(),
                    ))
                    .and_then(|result| result);
                match after {
                    Ok(after) if after.status == "completed" && !rejected => {
                        let text = after.payload["output"].as_str().unwrap_or("");
                        result.payload = json!({"output":output,"before_config":before,"after_config":text,"verification":"configuration_read_back","diff":line_diff(&before,text)});
                    }
                    _ => {
                        result.status = "unknown".into();
                        result.payload = json!({"output":output,"error":"configuration was sent but verification did not complete; inspect device before creating a new plan"});
                    }
                }
            }
        }
    }
    let status = match &outcome {
        Ok(v) if v.status == "completed" => OperationStatus::Executed,
        Ok(v) if v.status == "unknown" => OperationStatus::Unknown,
        Err(_) if plan.tool_id != "network_config" => OperationStatus::Unknown,
        _ => OperationStatus::Failed,
    };
    let worker_cancelled = matches!(&outcome, Ok(result) if result.status == "cancelled");
    let save_result = (|| -> AppResult<()> {
        let plans_owner = crate::operations::operation_plans_for(&service)?;
        let mut plans = plans_owner
            .lock()
            .map_err(|_| AppError::internal("operation state unavailable"))?;
        plans
            .get_mut(id)
            .ok_or_else(|| AppError::invalid_input("plan missing"))?
            .status = status;
        crate::operations::persist_operation_plans_for(&service, &plans)
    })();
    use crate::operation_result::{
        OperationExecutionRecord, OperationOutcome, OperationVerification,
    };
    let (output, mut message, after_config, diff, verified) = match outcome {
        Ok(result) => (
            result.payload["output"].as_str().unwrap_or("").to_owned(),
            result.payload["error"].as_str().unwrap_or("").to_owned(),
            result.payload["after_config"].as_str().map(str::to_owned),
            result.payload["diff"]
                .as_array()
                .map(|items| {
                    items
                        .iter()
                        .filter_map(Value::as_str)
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default(),
            result.payload["verification"] == "configuration_read_back",
        ),
        Err(error) => (String::new(), error.to_string(), None, Vec::new(), false),
    };
    let outcome = if save_result.is_err() || status == OperationStatus::Unknown {
        OperationOutcome::Unknown
    } else if status == OperationStatus::Executed {
        OperationOutcome::Completed
    } else if worker_cancelled || *cancel.borrow() {
        OperationOutcome::Cancelled
    } else {
        OperationOutcome::Failed
    };
    if let Err(error) = save_result {
        message =
            format!("operation result could not be saved; inspect device before retrying: {error}");
    }
    Ok(OperationExecutionRecord {
        plan_id: id.into(),
        outcome,
        output,
        message,
        before_config: (plan.tool_id == "network_config").then_some(before),
        after_config,
        diff,
        verification: if plan.tool_id != "network_config" {
            OperationVerification::NotRequired
        } else if verified {
            OperationVerification::ConfigurationReadBack
        } else {
            OperationVerification::Incomplete
        },
    })
}

pub(super) fn is_config_output_rejected(output: &str) -> bool {
    static REJECTED_RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    REJECTED_RE
        .get_or_init(|| {
            regex::Regex::new(
                r"(?im)(?:^\s*%\s*(?:invalid|incomplete|ambiguous|error|unknown|bad|unrecognized|command rejected|authorization failed)|^\s*(?:error|エラー)\s*:|syntax error)",
            )
            .expect("valid static config rejection regex")
        })
        .is_match(output)
}

pub(super) fn line_diff(before: &str, after: &str) -> Vec<String> {
    let old = before.lines().collect::<Vec<_>>();
    let new = after.lines().collect::<Vec<_>>();
    // Trim matching prefix and suffix so LCS only handles the changed window.
    let mut prefix = 0;
    while prefix < old.len() && prefix < new.len() && old[prefix] == new[prefix] {
        prefix += 1;
    }
    let mut old_end = old.len();
    let mut new_end = new.len();
    while old_end > prefix && new_end > prefix && old[old_end - 1] == new[new_end - 1] {
        old_end -= 1;
        new_end -= 1;
    }
    let a = &old[prefix..old_end];
    let b = &new[prefix..new_end];
    let m = a.len();
    let n = b.len();
    // Guard memory/time for extremely large changed sections.
    if m.saturating_mul(n) > 4_000_000 {
        let mut counts = std::collections::HashMap::<&str, isize>::new();
        for line in a {
            *counts.entry(line).or_insert(0) += 1;
        }
        let mut diff = Vec::new();
        let mut remaining_new = Vec::new();
        for line in b {
            if let Some(count) = counts.get_mut(line) {
                if *count > 0 {
                    *count -= 1;
                    continue;
                }
            }
            remaining_new.push(*line);
        }
        for line in a {
            if let Some(count) = counts.get_mut(line) {
                if *count > 0 {
                    *count -= 1;
                    diff.push(format!("- {line}"));
                }
            }
        }
        for line in remaining_new {
            diff.push(format!("+ {line}"));
        }
        return diff;
    }
    let width = n + 1;
    let mut dp = vec![0u32; (m + 1) * width];
    for i in (0..m).rev() {
        for j in (0..n).rev() {
            dp[i * width + j] = if a[i] == b[j] {
                dp[(i + 1) * width + (j + 1)] + 1
            } else {
                dp[(i + 1) * width + j].max(dp[i * width + (j + 1)])
            };
        }
    }
    let mut diff = Vec::new();
    let (mut i, mut j) = (0, 0);
    while i < m && j < n {
        if a[i] == b[j] {
            i += 1;
            j += 1;
        } else if dp[(i + 1) * width + j] >= dp[i * width + (j + 1)] {
            diff.push(format!("- {}", a[i]));
            i += 1;
        } else {
            diff.push(format!("+ {}", b[j]));
            j += 1;
        }
    }
    while i < m {
        diff.push(format!("- {}", a[i]));
        i += 1;
    }
    while j < n {
        diff.push(format!("+ {}", b[j]));
        j += 1;
    }
    diff
}
