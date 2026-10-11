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
pub(super) fn delete_agent_audit_for(
    service: &crate::MikomaiService,
    task_id: uuid::Uuid,
) -> Result<(), String> {
    service.update_internal("tasks", |value| {
        if let Some(records) = value.get_mut("agent") {
            records
                .as_object_mut()
                .ok_or("invalid agent audit schema")?
                .remove(&task_id.to_string());
        }
        Ok(())
    })
}
pub(super) fn delete_all_agent_audits_for(service: &crate::MikomaiService) -> Result<(), String> {
    service.update_internal("tasks", |value| {
        let tasks = value.as_object_mut().ok_or("invalid tasks schema")?;
        if tasks
            .get("agent")
            .is_some_and(|records| !records.is_object())
        {
            return Err("invalid agent audit schema".into());
        }
        tasks.remove("agent");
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

#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AgentTaskStatus {
    Pending,
    Running,
    AwaitingApproval,
    AwaitingInput,
    Completed,
    Failed,
    Unknown,
}
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AgentTaskSummary {
    pub task_id: String,
    pub started_at: String,
    pub goal: String,
    pub last_event_at: String,
    pub event_count: u64,
    pub status: AgentTaskStatus,
}
fn summarize_agent_audit(audit: &PersistedAgentAudit) -> AgentTaskSummary {
    use mikomai_core::TaskStatus as S;
    let status = match audit.snapshot.status {
        S::Pending => AgentTaskStatus::Pending,
        S::Running => AgentTaskStatus::Running,
        S::AwaitingApproval => AgentTaskStatus::AwaitingApproval,
        S::AwaitingInput => AgentTaskStatus::AwaitingInput,
        S::Completed => AgentTaskStatus::Completed,
        S::Failed => AgentTaskStatus::Failed,
        S::Unknown => AgentTaskStatus::Unknown,
    };
    AgentTaskSummary {
        task_id: audit.snapshot.task.id.to_string(),
        started_at: audit.started_at.to_rfc3339(),
        goal: audit.snapshot.task.goal.clone(),
        last_event_at: audit.last_event_at.to_rfc3339(),
        event_count: audit.events.len() as u64,
        status,
    }
}
pub(crate) fn agent_task_summaries(
    service: &crate::MikomaiService,
) -> Result<Vec<AgentTaskSummary>, String> {
    Ok(list_agent_audits_for(service)?
        .iter()
        .map(summarize_agent_audit)
        .collect())
}
pub(super) fn list_agent_audits_for(
    service: &crate::MikomaiService,
) -> Result<Vec<PersistedAgentAudit>, String> {
    let value = service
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

#[cfg(test)]
mod typed_history_tests {
    use super::*;
    #[test]
    #[ignore = "seeds isolated foreign-language history contracts"]
    fn seed_foreign_history_contract() {
        let root =
            std::env::var("MIKOMAI_TEST_HISTORY_PATH").expect("isolated fixture DB required");
        assert!(root.contains("mikomai-test-"));
        let service = crate::MikomaiService::at(root);
        let mut records = serde_json::Map::new();
        for (index, status) in [
            mikomai_core::TaskStatus::Pending,
            mikomai_core::TaskStatus::Running,
            mikomai_core::TaskStatus::AwaitingApproval,
            mikomai_core::TaskStatus::AwaitingInput,
            mikomai_core::TaskStatus::Completed,
            mikomai_core::TaskStatus::Failed,
            mikomai_core::TaskStatus::Unknown,
        ]
        .into_iter()
        .enumerate()
        {
            let mut snapshot = TaskSnapshot::new(format!("契約の履歴 {index}"));
            snapshot.task.id = uuid::Uuid::from_u128(index as u128 + 1);
            snapshot.status = status;
            let timestamp =
                chrono::DateTime::parse_from_rfc3339(&format!("2026-10-01T00:00:0{index}Z"))
                    .unwrap()
                    .to_utc();
            let audit = PersistedAgentAudit {
                snapshot,
                events: vec![serde_json::json!({"event_type":"task_started"})],
                started_at: timestamp,
                last_event_at: timestamp,
            };
            records.insert(
                audit.snapshot.task.id.to_string(),
                serde_json::to_value(audit).unwrap(),
            );
        }
        service
            .save_internal(
                "tasks",
                &serde_json::json!({"agent":records,"scheduled":{}}),
            )
            .unwrap();
    }
    #[test]
    fn malformed_history_is_storage_error_and_failed_deletion_preserves_document() {
        let engine = crate::api::test_engine();
        let bad = serde_json::json!({"agent":"invalid", "scheduled":{}});
        engine.service.save_internal("tasks", &bad).unwrap();
        assert_eq!(
            engine
                .query_request(crate::queries::Query::AgentTasks)
                .err()
                .unwrap()
                .code,
            crate::error::ErrorCode::Storage
        );
        assert!(delete_agent_audit_for(&engine.service, uuid::Uuid::new_v4()).is_err());
        assert!(delete_all_agent_audits_for(&engine.service).is_err());
        assert_eq!(engine.service.load_document("tasks").unwrap().unwrap(), bad);
        let id = engine
            .submit(crate::api::Command::DeleteAllAgentTasks)
            .unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        loop {
            let snapshot = engine.query(&id).unwrap();
            if snapshot.state.is_terminal() {
                assert_eq!(snapshot.state, crate::api::TaskState::Failed);
                assert!(snapshot.result.contains("invalid agent audit schema"));
                break;
            }
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(
            engine.service.load_document("tasks").unwrap().unwrap()["agent"],
            "invalid"
        );
        let reader = crate::api::Engine::new(engine.service.clone());
        assert_eq!(
            reader.query(&id).unwrap().state,
            crate::api::TaskState::Failed
        );
    }
}
