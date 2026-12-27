//! Operation audit records and persisted agent task history.
use crate::error::{AppError, AppResult};
#[cfg(test)]
use crate::service::shared_service;
use mikomai_core::domain::OperationPlan;
use mikomai_core::TaskSnapshot;

pub(super) struct CanonicalAudit {
    service: std::sync::Arc<crate::MikomaiService>,
}
impl CanonicalAudit {
    pub(crate) fn for_service(service: std::sync::Arc<crate::MikomaiService>) -> Self {
        Self { service }
    }
    pub(super) fn append(&self, record: &mikomai_core::audit::AuditRecord) -> AppResult<()> {
        self.service
            .update_internal("audit", |value| {
                if !value.is_array() {
                    if value == &serde_json::json!({}) {
                        *value = serde_json::json!([]);
                    } else {
                        return Err("invalid audit schema".into());
                    }
                }
                value
                    .as_array_mut()
                    .ok_or_else(|| "invalid audit schema".to_string())?
                    .push(serde_json::to_value(record).map_err(|e| e.to_string())?);
                Ok(())
            })
            .map_err(AppError::storage)
    }
    pub(super) fn list(&self, limit: usize) -> AppResult<Vec<mikomai_core::audit::AuditRecord>> {
        let value = self
            .service
            .load_document("audit")
            .map_err(AppError::storage)?
            .unwrap_or(serde_json::json!([]));
        let records: Vec<mikomai_core::audit::AuditRecord> =
            serde_json::from_value(value).map_err(|e| AppError::storage(e.to_string()))?;
        if records.iter().any(|r| !mikomai_core::audit::verify(r)) {
            return Err(AppError::storage("audit verification failed"));
        }
        Ok(records.into_iter().rev().take(limit).collect())
    }
}
pub(super) fn operation_audit_log_for(
    service: &std::sync::Arc<crate::MikomaiService>,
) -> CanonicalAudit {
    CanonicalAudit::for_service(service.clone())
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct PersistedAgentAudit {
    pub(super) snapshot: TaskSnapshot,
    pub(super) events: Vec<serde_json::Value>,
    pub(super) started_at: chrono::DateTime<chrono::Utc>,
    pub(super) last_event_at: chrono::DateTime<chrono::Utc>,
}

#[cfg(test)]
pub(super) fn read_agent_audit(task_id: uuid::Uuid) -> Result<Option<PersistedAgentAudit>, String> {
    read_agent_audit_for(&shared_service(), task_id)
}
fn agent_records(
    service: &crate::MikomaiService,
) -> Result<serde_json::Map<String, serde_json::Value>, String> {
    let mut value = service
        .load_document("tasks")?
        .unwrap_or(serde_json::json!({}));
    let tasks = value.as_object_mut().ok_or("invalid tasks schema")?;
    match tasks.remove("agent") {
        Some(serde_json::Value::Object(records)) => Ok(records),
        Some(_) => Err("invalid agent audit schema".into()),
        None => Ok(Default::default()),
    }
}
pub(crate) fn read_agent_audit_for(
    service: &crate::MikomaiService,
    task_id: uuid::Uuid,
) -> Result<Option<PersistedAgentAudit>, String> {
    let mut records = agent_records(service)?;
    records
        .remove(&task_id.to_string())
        .map(serde_json::from_value)
        .transpose()
        .map_err(|e| e.to_string())
}
pub(super) fn delete_agent_audit_for(
    service: &crate::MikomaiService,
    task_id: uuid::Uuid,
) -> Result<(), String> {
    service.update_internal("tasks", |value| {
        if let Some(records) = value
            .as_object_mut()
            .ok_or("invalid tasks schema")?
            .get_mut("agent")
        {
            let map = records
                .as_object_mut()
                .ok_or("invalid agent audit schema")?;
            if map.values().any(|v| !v.is_object()) {
                return Err("invalid agent audit schema".into());
            }
            map.remove(&task_id.to_string());
        }
        Ok(())
    })
}
pub(super) fn delete_all_agent_audits_for(service: &crate::MikomaiService) -> Result<(), String> {
    service.update_internal("tasks", |value| {
        let tasks = value.as_object_mut().ok_or("invalid tasks schema")?;
        if let Some(records) = tasks.get("agent") {
            let map = records.as_object().ok_or("invalid agent audit schema")?;
            if map.values().any(|v| !v.is_object()) {
                return Err("invalid agent audit schema".into());
            }
        }
        tasks.remove("agent");
        Ok(())
    })
}
#[cfg(test)]
pub(super) fn persist_agent_audit(
    snapshot: &TaskSnapshot,
    event: serde_json::Value,
) -> Result<(), String> {
    persist_agent_audit_for(&shared_service(), snapshot, event)
}
pub(crate) fn persist_agent_audit_for(
    service: &crate::MikomaiService,
    snapshot: &TaskSnapshot,
    event: serde_json::Value,
) -> Result<(), String> {
    service.update_internal("tasks", |value| {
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
) -> AppResult<Vec<AgentTaskSummary>> {
    Ok(list_agent_audits_for(service)?
        .iter()
        .map(summarize_agent_audit)
        .collect())
}
pub(super) fn list_agent_audits_for(
    service: &crate::MikomaiService,
) -> AppResult<Vec<PersistedAgentAudit>> {
    let mut audits: Vec<PersistedAgentAudit> = agent_records(service)
        .map_err(AppError::storage)?
        .into_values()
        .map(serde_json::from_value)
        .collect::<Result<_, _>>()
        .map_err(|e| AppError::storage(e.to_string()))?;
    audits.sort_by_key(|a| std::cmp::Reverse(a.last_event_at));
    Ok(audits)
}

pub(super) fn resume_saved_agent_task_for(
    service: &crate::MikomaiService,
    task_id: uuid::Uuid,
) -> AppResult<TaskSnapshot> {
    let mut snapshot = read_agent_audit_for(service, task_id)
        .map_err(AppError::storage)?
        .ok_or_else(|| AppError::not_found("agent task audit was not found"))?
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

#[cfg(test)]
pub(super) fn resume_saved_agent_task(task_id: uuid::Uuid) -> Result<TaskSnapshot, String> {
    resume_saved_agent_task_for(&shared_service(), task_id).map_err(String::from)
}

pub(super) fn audit_operation_for(
    service: &std::sync::Arc<crate::MikomaiService>,
    plan: &OperationPlan,
    outcome: &str,
    details: &serde_json::Value,
) {
    let record = mikomai_core::audit::record(
        plan.tool_id.clone(),
        plan.target.clone(),
        plan.operation_class,
        outcome,
        details,
    );
    if let Err(error) = operation_audit_log_for(service).append(&record) {
        eprintln!("operation audit write failed ({}): {error}", plan.tool_id);
    }
}

pub(crate) fn agent_history(
    service: &crate::MikomaiService,
    task_id: &str,
) -> Result<crate::history::AgentHistory, crate::error::AppError> {
    use crate::error::{AppError, ErrorCode};
    let id = uuid::Uuid::parse_str(task_id)
        .map_err(|_| AppError::new(ErrorCode::InvalidInput, false, "invalid agent task id"))?;
    let audit = read_agent_audit_for(service, id)
        .map_err(AppError::storage)?
        .ok_or_else(|| AppError::not_found("agent task audit was not found"))?;
    Ok(crate::history::make_history(
        summarize_agent_audit(&audit),
        &audit.events,
    ))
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
                events: serde_json::from_str(include_str!(
                    "../../../contracts/fixtures/agent-history-events.json"
                ))
                .unwrap(),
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
        let record = mikomai_core::audit::record(
            "config_apply",
            Some("router-a".into()),
            mikomai_core::OperationClass::Change,
            "executed",
            &serde_json::json!({"password":"fixture-secret", "large":u64::MAX}),
        );
        CanonicalAudit::for_service(std::sync::Arc::new(service))
            .append(&record)
            .unwrap();
    }
    #[test]
    fn malformed_history_is_storage_error_and_failed_deletion_preserves_document() {
        let engine = crate::api::test_engine();
        engine
            .service
            .graph()
            .unwrap()
            .store()
            .with_conn(|conn| {
                conn.execute(
                    "INSERT INTO tasks (id, bucket, raw_id, state, kind, result, record_json, updated_at)
                     VALUES ('agent:corrupt', 'agent', 'corrupt', 'failed', 'agent', '', '\"not-an-object\"', '2026-01-01T00:00:00Z')",
                    [],
                )
                .map_err(|e| e.to_string())?;
                Ok(())
            })
            .unwrap();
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
        let id = engine
            .submit(crate::api::Command::DeleteAllAgentTasks)
            .unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        loop {
            let snapshot = engine.query(&id).unwrap();
            if snapshot.state.is_terminal() {
                assert_eq!(snapshot.state, crate::api::TaskState::Failed);
                break;
            }
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let still_present: i64 = engine
            .service
            .graph()
            .unwrap()
            .store()
            .with_conn(|conn| {
                conn.query_row(
                    "SELECT COUNT(*) FROM tasks WHERE id = 'agent:corrupt'",
                    [],
                    |r| r.get(0),
                )
                .map_err(|e| e.to_string())
            })
            .unwrap();
        assert_eq!(still_present, 1);
        let reader = crate::api::Engine::new(engine.service.clone());
        assert_eq!(
            reader.query(&id).unwrap().state,
            crate::api::TaskState::Failed
        );
    }
}
