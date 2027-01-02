//! Agent progress reporting and audit persistence.
use crate::audit::persist_agent_audit_for;
use crate::chat::ChatListener;
use crate::debug_trace;
use mikomai_core::port::{ReportEvent, ReporterPort};
use mikomai_core::TaskSnapshot;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

pub(super) struct AgentReporter {
    pub(super) service: Arc<crate::MikomaiService>,
    pub(super) listener: Option<Arc<dyn ChatListener>>,
    pub(super) snapshots: Arc<Mutex<HashMap<uuid::Uuid, TaskSnapshot>>>,
    pub(super) answer_streamed: Arc<AtomicBool>,
}

impl ReporterPort for AgentReporter {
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
            if let Err(error) = persist_agent_audit_for(&self.service, &snapshot, safe_record) {
                eprintln!("agent audit persistence failed: {error}");
            }
        }
        let Some(listener) = &self.listener else {
            return;
        };
        match event {
            ReportEvent::TaskStarted { .. } => {
                let typed = crate::event_payload::TaskEventPayload::Progress {
                    progress: crate::event_payload::AgentProgress {
                        phase: "開始".into(),
                        next_action: "調査計画を作成".into(),
                        detail: "目的と対象を確認しています".into(),
                    },
                };
                if listener.emit_typed(crate::event_kind::TaskEventKind::Stream, typed) {
                    return;
                }
                listener.stream(
                    &format!(
                        "__MIKOMAI_AGENT_PROGRESS__{}",
                        serde_json::json!({"phase":"開始", "nextAction":"調査計画を作成", "detail":"目的と対象を確認しています"})
                    ),
                    false,
                );
            }
            ReportEvent::Evidence { evidence, .. } => {
                let detail: String =
                    mikomai_core::audit::redact(&serde_json::json!({"output":evidence.content}))
                        ["output"]
                        .as_str()
                        .unwrap_or("")
                        .chars()
                        .take(12000)
                        .collect();
                let typed = crate::event_payload::TaskEventPayload::Progress {
                    progress: crate::event_payload::AgentProgress {
                        phase: "結果整理".into(),
                        next_action: "追加調査または回答を判断".into(),
                        detail: detail.clone(),
                    },
                };
                if listener.emit_typed(crate::event_kind::TaskEventKind::Stream, typed) {
                    return;
                }
                listener.stream(
                    &format!(
                        "__MIKOMAI_AGENT_PROGRESS__{}",
                        serde_json::json!({"phase":"結果整理", "nextAction":"追加調査または回答を判断", "detail":detail})
                    ),
                    false,
                );
            }
            ReportEvent::ApprovalRequired { plan, message, .. } => {
                let typed = crate::event_payload::TaskEventPayload::Approval {
                    request: crate::event_payload::ApprovalRequest {
                        id: plan.id.to_string(),
                        plan_hash: plan.plan_hash.clone(),
                        tool_id: plan.tool_id.clone(),
                        target: plan.target.clone(),
                        rationale: plan.rationale.clone(),
                        status: plan.status,
                        args: plan.args.clone().into(),
                        message: message.clone(),
                    },
                };
                if listener.emit_typed(crate::event_kind::TaskEventKind::OperationPlan, typed) {
                    return;
                }
                listener.stream(
                    &format!(
                        "__MIKOMAI_APPROVAL_PLAN__{}\n{}",
                        serde_json::to_string(&plan).unwrap_or_default(),
                        message
                    ),
                    false,
                );
            }
            ReportEvent::Status { status, .. } if status.starts_with("dispatch:") => {
                listener.stream("", false);
            }
            ReportEvent::Status { status, .. } => {
                if let Ok(progress) =
                    serde_json::from_str::<crate::event_payload::AgentProgress>(&status)
                {
                    if listener.emit_typed(
                        crate::event_kind::TaskEventKind::Stream,
                        crate::event_payload::TaskEventPayload::Progress { progress },
                    ) {
                        return;
                    }
                }
                listener.stream(&format!("__MIKOMAI_AGENT_PROGRESS__{status}"), false);
            }
            ReportEvent::Completed { answer, .. } => {
                if !self.answer_streamed.load(Ordering::Relaxed) {
                    listener.stream(&answer, false);
                }
            }
        }
    }
}
