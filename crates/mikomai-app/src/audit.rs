//! Operation audit records and persisted agent task history.
use crate::bridge::{error_result, result, MikomaiResult};
use crate::service::shared_service;
use mikomai_core::domain::OperationPlan;
use mikomai_core::TaskSnapshot;
use std::ffi::{c_char, CStr};

pub(super) struct CanonicalAudit {
    service: std::sync::Arc<crate::MikomaiService>,
}
impl CanonicalAudit {
    pub(crate) fn for_service(service: std::sync::Arc<crate::MikomaiService>) -> Self {
        Self { service }
    }
    pub(super) fn append(&self, record: &mikomai_core::audit::AuditRecord) -> Result<(), String> {
        self.service.update_internal("audit", |value| {
            if !value.is_array() {
                if value == &serde_json::json!({}) {
                    *value = serde_json::json!([]);
                } else {
                    return Err("invalid audit schema".into());
                }
            }
            value
                .as_array_mut()
                .unwrap()
                .push(serde_json::to_value(record).map_err(|e| e.to_string())?);
            Ok(())
        })
    }
    pub(super) fn list(
        &self,
        limit: usize,
    ) -> Result<Vec<mikomai_core::audit::AuditRecord>, String> {
        let value = self
            .service
            .load_document("audit")?
            .unwrap_or(serde_json::json!([]));
        let records: Vec<mikomai_core::audit::AuditRecord> =
            serde_json::from_value(value).map_err(|e| e.to_string())?;
        if records.iter().any(|r| !mikomai_core::audit::verify(r)) {
            return Err("audit verification failed".into());
        }
        Ok(records.into_iter().rev().take(limit).collect())
    }
}
pub(super) fn operation_audit_log() -> Result<CanonicalAudit, String> {
    Ok(CanonicalAudit::for_service(shared_service()))
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct PersistedAgentAudit {
    pub(super) snapshot: TaskSnapshot,
    pub(super) events: Vec<serde_json::Value>,
    pub(super) started_at: chrono::DateTime<chrono::Utc>,
    pub(super) last_event_at: chrono::DateTime<chrono::Utc>,
}

pub(super) fn read_agent_audit(task_id: uuid::Uuid) -> Result<Option<PersistedAgentAudit>, String> {
    let value = shared_service()
        .load_document("tasks")?
        .unwrap_or(serde_json::json!({}));
    value
        .get("agent")
        .and_then(|v| v.get(task_id.to_string()))
        .cloned()
        .map(serde_json::from_value)
        .transpose()
        .map_err(|e| e.to_string())
}
pub(super) fn delete_agent_audit(task_id: uuid::Uuid) -> Result<(), String> {
    shared_service().update_internal("tasks", |value| {
        if let Some(records) = value
            .get_mut("agent")
            .and_then(serde_json::Value::as_object_mut)
        {
            records.remove(&task_id.to_string());
        }
        Ok(())
    })
}
pub(super) fn delete_all_agent_audits() -> Result<(), String> {
    shared_service().update_internal("tasks", |value| {
        value
            .as_object_mut()
            .ok_or("invalid tasks schema")?
            .remove("agent");
        Ok(())
    })
}
pub(super) fn persist_agent_audit(
    snapshot: &TaskSnapshot,
    event: serde_json::Value,
) -> Result<(), String> {
    shared_service().update_internal("tasks", |value| {
        if value.get("agent").is_none() {
            value["agent"] = serde_json::json!({});
        }
        let records = value["agent"]
            .as_object_mut()
            .ok_or("invalid tasks schema")?;
        let key = snapshot.task.id.to_string();
        let mut audit: PersistedAgentAudit = records
            .get(&key)
            .cloned()
            .map(serde_json::from_value)
            .transpose()
            .map_err(|e| e.to_string())?
            .unwrap_or_else(|| PersistedAgentAudit {
                snapshot: snapshot.clone(),
                events: Vec::new(),
                started_at: chrono::Utc::now(),
                last_event_at: chrono::Utc::now(),
            });
        audit.snapshot = snapshot.clone();
        audit.last_event_at = chrono::Utc::now();
        audit.events.push(event);
        records.insert(key, serde_json::to_value(audit).map_err(|e| e.to_string())?);
        Ok(())
    })
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct AgentTaskSummary {
    pub(super) task_id: uuid::Uuid,
    pub(super) started_at: chrono::DateTime<chrono::Utc>,
    pub(super) goal: String,
    pub(super) last_event_at: chrono::DateTime<chrono::Utc>,
    pub(super) event_count: usize,
    pub(super) status: String,
}

fn summarize_agent_audit(audit: &PersistedAgentAudit) -> AgentTaskSummary {
    let status = match audit.snapshot.status {
        mikomai_core::TaskStatus::Pending => "pending",
        mikomai_core::TaskStatus::Running => "running",
        mikomai_core::TaskStatus::AwaitingApproval => "awaiting_approval",
        mikomai_core::TaskStatus::AwaitingInput => "awaiting_input",
        mikomai_core::TaskStatus::Completed => "completed",
        mikomai_core::TaskStatus::Failed => "failed",
        mikomai_core::TaskStatus::Unknown => "unknown",
    }
    .to_string();
    AgentTaskSummary {
        task_id: audit.snapshot.task.id,
        started_at: audit.started_at,
        goal: audit.snapshot.task.goal.clone(),
        last_event_at: audit.last_event_at,
        event_count: audit.events.len(),
        status,
    }
}

pub(super) fn list_agent_audits() -> Result<Vec<PersistedAgentAudit>, String> {
    let value = shared_service()
        .load_document("tasks")?
        .unwrap_or(serde_json::json!({}));
    let mut audits: Vec<PersistedAgentAudit> = value
        .get("agent")
        .cloned()
        .unwrap_or(serde_json::json!({}))
        .as_object()
        .ok_or("invalid tasks schema")?
        .values()
        .cloned()
        .map(serde_json::from_value)
        .collect::<Result<_, _>>()
        .map_err(|e| e.to_string())?;
    audits.sort_by(|a, b| b.last_event_at.cmp(&a.last_event_at));
    Ok(audits)
}

pub(super) fn resume_saved_agent_task(task_id: uuid::Uuid) -> Result<TaskSnapshot, String> {
    let mut snapshot = read_agent_audit(task_id)?
        .ok_or_else(|| "agent task audit was not found".to_string())?
        .snapshot;
    snapshot.task.id = uuid::Uuid::new_v4();
    snapshot.status = mikomai_core::TaskStatus::Pending;
    snapshot.evidence.push(mikomai_core::Evidence::from_tool(
        "Investigation resumed from its stored observations; previous operation history remains immutable.",
        None,
        Some("agent_task_resume".into()),
    ));
    Ok(snapshot)
}

pub(super) fn audit_operation(plan: &OperationPlan, outcome: &str, details: &serde_json::Value) {
    let record = mikomai_core::audit::record(
        plan.tool_id.clone(),
        plan.target.clone(),
        plan.operation_class,
        outcome,
        details,
    );
    if let Err(error) = operation_audit_log().and_then(|log| log.append(&record)) {
        eprintln!("operation audit write failed ({}): {error}", plan.tool_id);
    }
}

pub fn mikomai_operation_audit_list() -> MikomaiResult {
    match operation_audit_log()
        .and_then(|log| serde_json::to_string(&log.list(500)?).map_err(|error| error.to_string()))
    {
        Ok(value) => result(0, value),
        Err(error) => error_result(error),
    }
}

pub fn mikomai_agent_task_list() -> MikomaiResult {
    match list_agent_audits().and_then(|audits| {
        let summaries = audits.iter().map(summarize_agent_audit).collect::<Vec<_>>();
        serde_json::to_string(&summaries).map_err(|error| error.to_string())
    }) {
        Ok(value) => result(0, value),
        Err(error) => error_result(error),
    }
}

pub unsafe fn mikomai_agent_task_history(id: *const c_char) -> MikomaiResult {
    if id.is_null() {
        return error_result("agent task id must not be null".into());
    }
    let caught = std::panic::catch_unwind(|| {
        let id = CStr::from_ptr(id)
            .to_str()
            .map_err(|error| error.to_string())?;
        let id = uuid::Uuid::parse_str(id).map_err(|error| error.to_string())?;
        let audit =
            read_agent_audit(id)?.ok_or_else(|| "agent task audit was not found".to_string())?;
        serde_json::to_string(&serde_json::json!({
            "summary": summarize_agent_audit(&audit),
            "snapshot": audit.snapshot,
            "events": audit.events,
        }))
        .map_err(|error| error.to_string())
    });
    match caught {
        Ok(Ok(value)) => result(0, value),
        Ok(Err(error)) => error_result(error),
        Err(_) => error_result("agent task audit lookup failed unexpectedly".into()),
    }
}

pub unsafe fn mikomai_agent_task_delete(id: *const c_char) -> MikomaiResult {
    if id.is_null() {
        return error_result("agent task id must not be null".into());
    }
    let caught = std::panic::catch_unwind(|| {
        let id = CStr::from_ptr(id)
            .to_str()
            .map_err(|error| error.to_string())?;
        let id = uuid::Uuid::parse_str(id).map_err(|error| error.to_string())?;
        delete_agent_audit(id)
    });
    match caught {
        Ok(Ok(())) => result(0, "success".into()),
        Ok(Err(error)) => error_result(error),
        Err(_) => error_result("agent task deletion failed unexpectedly".into()),
    }
}

pub fn mikomai_agent_task_delete_all() -> MikomaiResult {
    match delete_all_agent_audits() {
        Ok(()) => result(0, "success".into()),
        Err(error) => error_result(error),
    }
}
