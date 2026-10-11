//! Agent progress reporting and audit persistence.
use crate::audit::persist_agent_audit;
use crate::bridge::MikomaiStreamCallback;
use crate::debug_trace;
use mikomai_core::port::{ReportEvent, ReporterPort};
use mikomai_core::TaskSnapshot;
use std::collections::HashMap;
use std::ffi::CString;
use std::sync::{Arc, Mutex};

pub(super) struct FfiAgentReporter {
    pub(super) callback: Option<MikomaiStreamCallback>,
    pub(super) context: usize,
    pub(super) snapshots: Arc<Mutex<HashMap<uuid::Uuid, TaskSnapshot>>>,
}

impl ReporterPort for FfiAgentReporter {
    fn report(&self, event: ReportEvent) {
        let mut snapshot_for_audit = None;
        if let Ok(mut snapshots) = self.snapshots.lock() {
            match &event {
                ReportEvent::TaskStarted { task_id } => {
                    if let Some(task) = snapshots.get_mut(task_id) {
                        task.status = mikomai_core::domain::TaskStatus::Running;
                    }
                }
                ReportEvent::Evidence { task_id, evidence } => {
                    if let Some(task) = snapshots.get_mut(task_id) {
                        task.evidence.push(evidence.clone());
                    }
                }
                ReportEvent::ApprovalRequired { task_id, .. } => {
                    if let Some(task) = snapshots.get_mut(task_id) {
                        task.status = mikomai_core::domain::TaskStatus::AwaitingApproval;
                    }
                }
                ReportEvent::Completed { task_id, .. } => {
                    if let Some(task) = snapshots.get_mut(task_id) {
                        task.status = mikomai_core::domain::TaskStatus::Completed;
                    }
                }
                ReportEvent::Status { .. } => {}
            }
            let task_id = match &event {
                ReportEvent::TaskStarted { task_id }
                | ReportEvent::Evidence { task_id, .. }
                | ReportEvent::ApprovalRequired { task_id, .. }
                | ReportEvent::Status { task_id, .. }
                | ReportEvent::Completed { task_id, .. } => task_id,
            };
            snapshot_for_audit = snapshots.get(task_id).cloned();
        }
        if let Some(snapshot) = snapshot_for_audit {
            let timestamp = chrono::Utc::now();
            let record = match &event {
                ReportEvent::TaskStarted { task_id } => serde_json::json!({
                    "event_type":"task_started", "task_id":task_id, "goal":snapshot.task.goal,
                    "timestamp":timestamp
                }),
                ReportEvent::Evidence { task_id, evidence } => serde_json::json!({
                    "event_type":"observation", "task_id":task_id, "evidence":evidence,
                    "timestamp":timestamp
                }),
                ReportEvent::ApprovalRequired {
                    task_id,
                    plan,
                    message,
                } => serde_json::json!({
                    "event_type":"approval_required", "task_id":task_id,
                    "plan":plan, "message":message, "timestamp":timestamp
                }),
                ReportEvent::Status { task_id, status } => serde_json::json!({
                    "event_type":"state_updated", "task_id":task_id, "status":status,
                    "timestamp":timestamp
                }),
                ReportEvent::Completed { task_id, answer } => serde_json::json!({
                    "event_type":"finished", "task_id":task_id, "answer":answer,
                    "timestamp":timestamp
                }),
            };
            debug_trace::emit("agent_event", record.clone());
            let safe_record = mikomai_core::audit::redact(&record);
            if let Err(error) = persist_agent_audit(&snapshot, safe_record) {
                eprintln!("agent audit persistence failed: {error}");
            }
        }
        let Some(callback) = self.callback else {
            return;
        };
        let text = match event {
            ReportEvent::TaskStarted { .. } => {
                format!(
                    "__MIKOMAI_AGENT_PROGRESS__{}",
                    serde_json::json!({"phase":"開始", "nextAction":"調査計画を作成", "detail":"目的と対象を確認しています"})
                )
            }
            ReportEvent::Evidence { evidence, .. } => format!(
                "__MIKOMAI_AGENT_PROGRESS__{}",
                serde_json::json!({"phase":"結果整理", "nextAction":"追加調査または回答を判断", "detail":mikomai_core::audit::redact(&serde_json::json!({"output":evidence.content}))["output"].as_str().unwrap_or("").chars().take(12000).collect::<String>()})
            ),
            ReportEvent::ApprovalRequired { plan, message, .. } => format!(
                "__MIKOMAI_APPROVAL_PLAN__{}\n{}",
                serde_json::to_string(&plan).unwrap_or_default(),
                message
            ),
            ReportEvent::Status { status, .. } if status.starts_with("dispatch:") => String::new(),
            ReportEvent::Status { status, .. } => format!("__MIKOMAI_AGENT_PROGRESS__{status}"),
            ReportEvent::Completed { answer, .. } => answer,
        };
        if let Ok(text) = CString::new(text.replace('\0', "")) {
            unsafe {
                callback(text.as_ptr(), 0, self.context as *mut std::ffi::c_void);
            }
        }
    }
}
