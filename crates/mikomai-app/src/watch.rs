//! Service-owned scheduled task runtime, multi-step read-only execution, Nev fallback, and chat proposals.
use crate::{
    api::{Command, Engine, TaskContext},
    service::shared_service,
};
pub use mikomai_core::watch as domain;
use std::collections::HashMap;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use tokio::{
    sync::{watch, Notify},
    task::JoinHandle,
};

const STORE_DOC_KEY: &str = "scheduled_tasks";

pub(crate) struct WatchController {
    runtime: Arc<WatchRuntime>,
    stop: watch::Sender<bool>,
    driver: Option<JoinHandle<()>>,
}
struct WatchRuntime {
    service: Arc<mikomai_adapters::portable_watch::PortableWatchService>,
    active: AtomicBool,
    jobs: Mutex<HashMap<String, String>>,
    idle: Notify,
    _owner: mikomai_adapters::watch_owner::WatchOwnerLease,
}
impl Drop for WatchController {
    fn drop(&mut self) {
        self.runtime.active.store(false, Ordering::SeqCst);
        self.stop.send_replace(true);
    }
}
pub(crate) struct RunGuard {
    runtime: Arc<WatchRuntime>,
    task_id: String,
}
impl Drop for RunGuard {
    fn drop(&mut self) {
        if let Ok(mut jobs) = self.runtime.jobs.lock() {
            jobs.remove(&self.task_id);
        }
        self.runtime.idle.notify_waiters();
    }
}
fn state() -> Arc<Mutex<Option<WatchController>>> {
    shared_service()
        .watch_runtime
        .get_or_init(|| Arc::new(Mutex::new(None)))
        .clone()
}
fn active_runtime() -> Result<Arc<WatchRuntime>, String> {
    let owner = state();
    let state = owner
        .lock()
        .map_err(|_| "Task runtime state is unavailable")?;
    state
        .as_ref()
        .filter(|s| s.runtime.active.load(Ordering::SeqCst))
        .map(|s| s.runtime.clone())
        .ok_or_else(|| "Task scheduler has not been started".into())
}
fn active_watch_service(
) -> Result<Arc<mikomai_adapters::portable_watch::PortableWatchService>, String> {
    Ok(active_runtime()?.service.clone())
}
pub(crate) fn start() -> Result<(), String> {
    let owner = state();
    let mut state = owner
        .lock()
        .map_err(|_| "Task runtime state is unavailable")?;
    if state.is_some() {
        return Ok(());
    }
    let engine = crate::api::current_engine();
    let service = shared_service();
    service.graph()?;
    let lease =
        mikomai_adapters::watch_owner::WatchOwnerLease::try_acquire(&service.database_path()?)?;
    let watches = load_definitions(&service).map_err(String::from)?;
    let weak_owner = Arc::downgrade(&service);
    let store = Arc::new(
        mikomai_adapters::portable_watch::PortableWatchService::with_store(
            watches,
            Arc::new(move |watches| {
                weak_owner
                    .upgrade()
                    .ok_or("Task service has been released")?
                    .save_internal(
                        STORE_DOC_KEY,
                        &serde_json::to_value(watches).map_err(|e| e.to_string())?,
                    )
            }),
        )?,
    );
    let runtime = Arc::new(WatchRuntime {
        service: store,
        active: AtomicBool::new(true),
        jobs: Mutex::new(HashMap::new()),
        idle: Notify::new(),
        _owner: lease,
    });
    let (stop, mut stopped) = watch::channel(false);
    let weak_runtime = Arc::downgrade(&runtime);
    let weak_engine = Arc::downgrade(&engine);
    let driver = service.runtime()?.spawn(async move {
        let mut tick = tokio::time::interval(std::time::Duration::from_secs(1));
        loop {
            tokio::select! {
                _ = tick.tick() => {
                    let (Some(runtime), Some(engine)) = (weak_runtime.upgrade(), weak_engine.upgrade()) else { break; };
                    if !runtime.active.load(Ordering::SeqCst) { break; }
                    if let Ok(ids) = runtime.service.due_at(chrono::Utc::now()) {
                        for id in ids {
                            if runtime.jobs.lock().map(|jobs| jobs.values().any(|running| running == &id.to_string())).unwrap_or(true) { continue; }
                            let _ = engine.submit(Command::RunWatch { watch_id: id.to_string() });
                        }
                    }
                }
                changed = stopped.changed() => { if changed.is_err() || *stopped.borrow() { break; } }
            }
        }
    });
    *state = Some(WatchController {
        runtime,
        stop,
        driver: Some(driver),
    });
    Ok(())
}
pub(crate) async fn stop(engine: &Arc<Engine>) -> Result<(), String> {
    let owner = state();
    let controller = owner
        .lock()
        .map_err(|_| "Task runtime state is unavailable")?
        .take();
    if let Some(mut controller) = controller {
        controller.runtime.active.store(false, Ordering::SeqCst);
        controller.stop.send_replace(true);
        if let Some(driver) = controller.driver.take() {
            driver.await.map_err(|_| "Task scheduler failed to stop")?;
        }
        let tasks: Vec<_> = controller
            .runtime
            .jobs
            .lock()
            .map_err(|_| "Task jobs unavailable")?
            .keys()
            .cloned()
            .collect();
        for id in &tasks {
            let _ = engine.cancel(id);
        }
        loop {
            let idle = controller.runtime.idle.notified();
            if controller
                .runtime
                .jobs
                .lock()
                .map_err(|_| "Task jobs unavailable")?
                .is_empty()
            {
                break;
            }
            idle.await;
        }
        tokio::time::timeout(std::time::Duration::from_secs(5), async {
            while tasks.iter().any(|id| {
                engine
                    .query(id)
                    .map(|snapshot| !snapshot.state.is_terminal())
                    .unwrap_or(false)
            }) {
                tokio::time::sleep(std::time::Duration::from_millis(5)).await;
            }
        })
        .await
        .map_err(|_| "Task run terminal journal was not confirmed")?;
    }
    Ok(())
}

struct NativeProbe;
impl mikomai_adapters::portable_watch::WatchPrimitiveExecutor for NativeProbe {
    fn execute<'a>(
        &'a self,
        step: &'a domain::TaskStep,
    ) -> mikomai_adapters::portable_watch::WatchFuture<
        'a,
        Result<mikomai_adapters::portable_watch::StepExecutionOutput, String>,
    > {
        let step = step.clone();
        Box::pin(async move {
            let context = TaskContext::current().ok_or("task context missing")?;
            let command_label = step.display_command();
            let target_label = step
                .device
                .clone()
                .or_else(|| step.host.clone())
                .unwrap_or_else(|| "localhost".into());
            let output = tokio::task::spawn_blocking(move || {
                context.scope_sync(|| execute_task_step(&step, true))
            })
            .await
            .map_err(|_| "task step worker failed")??;
            Ok(mikomai_adapters::portable_watch::StepExecutionOutput {
                command: command_label,
                target: target_label,
                output,
            })
        })
    }

    fn decision_port(&self) -> Option<&dyn mikomai_core::nev::DecisionPort> {
        Some(&crate::llm_runtime::RUNTIME_DECISION_PORT)
    }
}

pub(crate) fn execute_task_step(step: &domain::TaskStep, watch_run: bool) -> Result<String, String> {
    step.validate()?;
    let tool = step.tool.wire_name();
    let target = match step.device.as_deref() {
        Some(device) => serde_json::json!({ "hostname": device }),
        None => serde_json::json!({}),
    };
    let mut args = match &step.params {
        Some(serde_json::Value::Object(map)) => map.clone(),
        _ => serde_json::Map::new(),
    };
    args.insert("watch_run".into(), serde_json::json!(watch_run));
    if let Some(cmd) = &step.command {
        args.insert("command".into(), serde_json::json!(cmd));
    }
    if let Some(resource) = &step.resource {
        args.insert("resource".into(), serde_json::json!(resource));
    }
    if let Some(iface) = &step.interface {
        args.insert("interface".into(), serde_json::json!(iface));
    }
    if let Some(host) = &step.host {
        args.insert("host".into(), serde_json::json!(host));
    }
    if let Some(dest) = &step.destination {
        args.insert("destination".into(), serde_json::json!(dest));
    }
    if let Some(scope) = &step.scope {
        args.insert("scope".into(), serde_json::json!(scope));
    }
    if let Some(count) = step.count {
        args.insert("count".into(), serde_json::json!(count));
    }
    if let Some(size) = step.size {
        args.insert("size".into(), serde_json::json!(size));
    }
    if let Some(df) = step.df {
        args.insert("df".into(), serde_json::json!(df));
    }
    if let Some(port) = step.port {
        args.insert("port".into(), serde_json::json!(port));
    }
    crate::native_execution::execute_tool(tool, &target, &serde_json::Value::Object(args))
}

pub(crate) fn step_args_json(step: &domain::TaskStep) -> serde_json::Value {
    let mut args = match &step.params {
        Some(serde_json::Value::Object(map)) => map.clone(),
        _ => serde_json::Map::new(),
    };
    if let Some(device) = &step.device {
        args.entry("device")
            .or_insert_with(|| serde_json::json!(device));
    }
    if let Some(cmd) = &step.command {
        args.insert("command".into(), serde_json::json!(cmd));
    }
    if let Some(resource) = &step.resource {
        args.insert("resource".into(), serde_json::json!(resource));
    }
    if let Some(iface) = &step.interface {
        args.insert("interface".into(), serde_json::json!(iface));
    }
    if let Some(host) = &step.host {
        args.insert("host".into(), serde_json::json!(host));
    }
    if let Some(dest) = &step.destination {
        args.insert("destination".into(), serde_json::json!(dest));
    }
    if let Some(scope) = &step.scope {
        args.insert("scope".into(), serde_json::json!(scope));
    }
    if let Some(count) = step.count {
        args.insert("count".into(), serde_json::json!(count));
    }
    if let Some(size) = step.size {
        args.insert("size".into(), serde_json::json!(size));
    }
    if let Some(df) = step.df {
        args.insert("df".into(), serde_json::json!(df));
    }
    if let Some(port) = step.port {
        args.insert("port".into(), serde_json::json!(port));
    }
    serde_json::Value::Object(args)
}

pub(crate) fn format_deterministic_report(goal: &str, records: &[domain::StepRunRecord]) -> String {
    let succeeded = records.iter().filter(|r| r.error.is_none()).count();
    let failed = records.len() - succeeded;
    let mut lines = vec![format!(
        "### 決定的な再実行結果（LLM不使用）\n対象: {goal}\n結果: 成功 {succeeded}件 / 失敗 {failed}件"
    )];
    for (idx, record) in records.iter().enumerate() {
        let status = if record.error.is_none() {
            "成功"
        } else {
            "失敗"
        };
        let header = format!(
            "\n#### {}. [{}] `{}` — {} ({}ms)",
            idx + 1,
            record.target,
            record.command,
            status,
            record.duration_ms
        );
        lines.push(header);
        if let Some(err) = record.error.as_deref().filter(|s| !s.is_empty()) {
            lines.push(format!("エラー:\n```\n{err}\n```"));
        } else {
            let output = if record.output.trim().is_empty() {
                "（出力なし）"
            } else {
                record.output.trim_end()
            };
            lines.push(format!("```\n{output}\n```"));
        }
    }
    lines.join("\n")
}

pub(crate) async fn rerun_agent_task_deterministic(
    service: &Arc<crate::MikomaiService>,
    task_id: uuid::Uuid,
    cancel: &watch::Receiver<bool>,
) -> Result<String, String> {
    let history = crate::audit::agent_history(service, &task_id.to_string())
        .map_err(|e| e.user_message)?;
    if history.deterministic_steps.is_empty() {
        return Err("この履歴からは決定的に再実行できる読み取り専用ステップを抽出できません。".into());
    }
    let goal = history.summary.goal.clone();
    let steps = history.deterministic_steps;

    let mut snapshot = mikomai_core::TaskSnapshot::new(goal.clone())
        .with_status(mikomai_core::domain::TaskStatus::Running);
    let new_task_id = snapshot.task.id;
    let start_event = mikomai_core::audit::redact(&serde_json::json!({
        "event_type": "task_started",
        "task_id": new_task_id,
        "goal": goal,
        "source_task_id": task_id,
        "mode": "deterministic_rerun",
        "timestamp": chrono::Utc::now(),
    }));
    let _ = crate::audit::persist_agent_audit_for(service, &snapshot, start_event);

    let mut records = Vec::with_capacity(steps.len());
    let context = TaskContext::current();
    for step in steps {
        if *cancel.borrow() {
            snapshot.status = mikomai_core::domain::TaskStatus::Failed;
            let _ = crate::audit::persist_agent_audit_for(
                service,
                &snapshot,
                serde_json::json!({
                    "event_type": "finished",
                    "task_id": new_task_id,
                    "error": "cancelled",
                    "timestamp": chrono::Utc::now(),
                }),
            );
            return Err("cancelled".into());
        }
        let target_label = step
            .device
            .clone()
            .or_else(|| step.host.clone())
            .unwrap_or_else(|| "localhost".into());
        let command_label = step.display_command();
        let args_json = step_args_json(&step);
        let started = std::time::Instant::now();
        let step_clone = step.clone();
        let ctx_clone = context.clone();
        let result = tokio::task::spawn_blocking(move || {
            if let Some(ctx) = ctx_clone {
                ctx.scope_sync(|| execute_task_step(&step_clone, false))
            } else {
                execute_task_step(&step_clone, false)
            }
        })
        .await
        .map_err(|_| "deterministic rerun worker failed".to_owned())?;
        let duration_ms = started.elapsed().as_millis() as u64;
        let (output, error, success) = match result {
            Ok(out) => (out, None, true),
            Err(err) => (String::new(), Some(err), false),
        };
        let mut evidence = mikomai_core::Evidence::from_tool(
            if success {
                output.clone()
            } else {
                error.clone().unwrap_or_default()
            },
            Some(target_label.clone()),
            Some(step.tool.wire_name().to_owned()),
        );
        evidence.source.request = Some(args_json.to_string());
        evidence.source.success = Some(success);
        snapshot.evidence.push(evidence.clone());
        let obs_event = mikomai_core::audit::redact(&serde_json::json!({
            "event_type": "observation",
            "task_id": new_task_id,
            "evidence": evidence,
            "timestamp": chrono::Utc::now(),
        }));
        let _ = crate::audit::persist_agent_audit_for(service, &snapshot, obs_event);

        records.push(domain::StepRunRecord {
            step_id: step.id,
            tool: step.tool,
            target: target_label,
            command: command_label,
            output,
            error,
            duration_ms,
        });
    }

    let report = format_deterministic_report(&goal, &records);
    let any_failed = records.iter().any(|r| r.error.is_some());
    snapshot.status = if any_failed {
        mikomai_core::domain::TaskStatus::Failed
    } else {
        mikomai_core::domain::TaskStatus::Completed
    };
    let finish_event = mikomai_core::audit::redact(&serde_json::json!({
        "event_type": "finished",
        "task_id": new_task_id,
        "answer": report,
        "timestamp": chrono::Utc::now(),
    }));
    let _ = crate::audit::persist_agent_audit_for(service, &snapshot, finish_event);
    Ok(report)
}

pub(crate) fn register_task_from_history(
    service: &Arc<crate::MikomaiService>,
    task_id: uuid::Uuid,
    schedule_text: &str,
) -> Result<WatchChangeRecord, String> {
    let history = crate::audit::agent_history(service, &task_id.to_string())
        .map_err(|e| e.user_message)?;
    if history.deterministic_steps.is_empty() {
        return Err("この履歴からは定期実行可能な読み取り専用ステップを抽出できません。".into());
    }
    let schedule = domain::resolve_schedule_with_nev(
        schedule_text,
        Some(&crate::llm_runtime::RUNTIME_DECISION_PORT),
    )?;
    let name = history.summary.goal.trim();
    let name = if name.is_empty() {
        history
            .deterministic_steps
            .first()
            .map(domain::TaskStep::display_command)
            .unwrap_or_else(|| "定期タスク".into())
    } else {
        name.to_owned()
    };
    let ir = domain::ExecutionIr {
        version: 1,
        schedule,
        steps: history.deterministic_steps,
        success_rules: vec![domain::SuccessRule::NoError],
        semantic_criterion: None,
        notification: domain::NotificationPolicy::default(),
    };
    ir.validate()?;
    let _ = start();
    WatchMutation::Create {
        request: domain::CreateWatchRequest { name, ir },
    }
    .apply()
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WatchRunOutcome {
    Completed,
    Failed,
    Cancelled,
    Skipped,
}
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct WatchRunResult {
    pub watch_id: String,
    pub outcome: WatchRunOutcome,
    pub record: Option<domain::WatchRunRecord>,
}
impl WatchRunResult {
    pub(crate) fn display_text(&self) -> String {
        if let Some(error) = self.record.as_ref().and_then(|r| r.error.clone()) {
            return error;
        }
        if let Some(record) = &self.record {
            if !record.judgment_reason.is_empty() {
                return record.judgment_reason.clone();
            }
        }
        match self.outcome {
            WatchRunOutcome::Skipped => "タスクを見送りました".into(),
            WatchRunOutcome::Cancelled => "タスクを中止しました".into(),
            WatchRunOutcome::Failed => "タスクが失敗しました".into(),
            WatchRunOutcome::Completed => "タスクを実行しました".into(),
        }
    }
    pub(crate) fn terminal_kind(&self) -> crate::event_kind::TaskEventKind {
        match self.outcome {
            WatchRunOutcome::Completed | WatchRunOutcome::Skipped => {
                crate::event_kind::TaskEventKind::Completed
            }
            WatchRunOutcome::Failed => crate::event_kind::TaskEventKind::Failed,
            WatchRunOutcome::Cancelled => crate::event_kind::TaskEventKind::Cancelled,
        }
    }
}
pub(crate) async fn run(
    watch_id: String,
    cancel: &watch::Receiver<bool>,
) -> Result<(WatchRunResult, RunGuard), String> {
    let runtime = active_runtime()?;
    let task_id = TaskContext::current()
        .ok_or("task context missing")?
        .id;
    runtime
        .jobs
        .lock()
        .map_err(|_| "Task jobs unavailable")?
        .insert(task_id.clone(), watch_id.clone());
    let guard = RunGuard {
        runtime: runtime.clone(),
        task_id,
    };
    if !runtime.active.load(Ordering::SeqCst) || *cancel.borrow() {
        return Err("cancelled".into());
    }
    let id = uuid::Uuid::parse_str(&watch_id).map_err(|e| e.to_string())?;
    let record = runtime.service.run_now(id, &NativeProbe).await?;
    let outcome = if *cancel.borrow() {
        WatchRunOutcome::Cancelled
    } else if let Some(ref rec) = record {
        match rec.outcome {
            domain::RunOutcome::Cancelled => WatchRunOutcome::Cancelled,
            domain::RunOutcome::Failed => WatchRunOutcome::Failed,
            domain::RunOutcome::Succeeded | domain::RunOutcome::Indeterminate => {
                WatchRunOutcome::Completed
            }
        }
    } else {
        WatchRunOutcome::Skipped
    };
    Ok((
        WatchRunResult {
            watch_id: id.to_string(),
            outcome,
            record,
        },
        guard,
    ))
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub enum WatchMutation {
    Create {
        request: mikomai_core::watch::CreateWatchRequest,
    },
    Update {
        id: String,
        request: mikomai_core::watch::UpdateWatchRequest,
    },
    SetEnabled {
        id: String,
        enabled: bool,
    },
    Delete {
        id: String,
    },
    DeleteRun {
        id: String,
        run_id: String,
    },
    ClearUnread {
        id: String,
    },
}
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct WatchChangeRecord {
    pub id: String,
    pub definition: Option<mikomai_core::watch::WatchDefinition>,
}
impl WatchMutation {
    pub(crate) fn validate(&self) -> Result<(), crate::error::AppError> {
        use crate::error::{AppError, ErrorCode};
        let invalid = |e| AppError::new(ErrorCode::InvalidInput, false, e);
        let (id, request) = match self {
            Self::Create { request } => (None, Some((&request.name, &request.ir))),
            Self::Update { id, request } => (Some(id), Some((&request.name, &request.ir))),
            Self::SetEnabled { id, .. } | Self::Delete { id } | Self::ClearUnread { id } => {
                (Some(id), None)
            }
            Self::DeleteRun { id, run_id } => {
                uuid::Uuid::parse_str(run_id).map_err(|_| invalid("invalid run id".to_owned()))?;
                (Some(id), None)
            }
        };
        if let Some(id) = id {
            uuid::Uuid::parse_str(id).map_err(|_| invalid("invalid task id".to_owned()))?;
        }
        if let Some((name, ir)) = request {
            if name.trim().is_empty() {
                return Err(invalid("Task name is required".to_owned()));
            }
            ir.validate().map_err(invalid)?;
        }
        Ok(())
    }
    pub(crate) fn apply(self) -> Result<WatchChangeRecord, String> {
        let service = active_watch_service()?;
        let definition = match self {
            Self::Create { request } => service.create(request)?,
            Self::Update { id, request } => service.update(
                uuid::Uuid::parse_str(&id).map_err(|e| e.to_string())?,
                request,
            )?,
            Self::SetEnabled { id, enabled } => {
                let id = uuid::Uuid::parse_str(&id).map_err(|e| e.to_string())?;
                if enabled {
                    service.enable(id)?
                } else {
                    service.disable(id)?
                }
            }
            Self::Delete { id } => {
                let parsed = uuid::Uuid::parse_str(&id).map_err(|e| e.to_string())?;
                service.delete(parsed)?;
                return Ok(WatchChangeRecord {
                    id: parsed.to_string(),
                    definition: None,
                });
            }
            Self::DeleteRun { id, run_id } => {
                let parsed_id = uuid::Uuid::parse_str(&id).map_err(|e| e.to_string())?;
                let parsed_run = uuid::Uuid::parse_str(&run_id).map_err(|e| e.to_string())?;
                service.delete_run(parsed_id, parsed_run)?
            }
            Self::ClearUnread { id } => {
                let parsed_id = uuid::Uuid::parse_str(&id).map_err(|e| e.to_string())?;
                service.clear_unread(parsed_id)?
            }
        };
        Ok(WatchChangeRecord {
            id: definition.id.to_string(),
            definition: Some(definition),
        })
    }
}
pub(crate) fn load_definitions(
    service: &crate::MikomaiService,
) -> Result<Vec<mikomai_core::watch::WatchDefinition>, crate::error::AppError> {
    let value = service
        .load_document(STORE_DOC_KEY)
        .map_err(crate::error::AppError::storage)?
        .unwrap_or(serde_json::json!([]));
    let watches: Vec<mikomai_core::watch::WatchDefinition> = serde_json::from_value(value)
        .map_err(|e| crate::error::AppError::storage(e.to_string()))?;
    for watch in &watches {
        watch
            .ir
            .validate()
            .map_err(crate::error::AppError::storage)?;
    }
    Ok(watches)
}

/// Detects explicit natural-language requests to create/pause/resume/delete/update a
/// scheduled task from chat and produces a typed proposal for user approval.
pub(crate) fn maybe_propose_from_chat(
    service: &crate::MikomaiService,
    message: &str,
    devices: &[crate::chat_input::RegisteredDevice],
) -> Option<domain::TaskProposal> {
    let trimmed = message.trim();
    let lower = trimmed.to_ascii_lowercase();
    let task_keyword = trimmed.contains("定期")
        || trimmed.contains("タスク")
        || trimmed.contains("スケジュール")
        || trimmed.contains("予約")
        || lower.contains("schedule");
    if !task_keyword {
        return None;
    }

    let action_intent = trimmed.contains("作成")
        || trimmed.contains("登録")
        || trimmed.contains("起票")
        || trimmed.contains("追加")
        || trimmed.contains("設定")
        || trimmed.contains("実行して")
        || trimmed.contains("確認して")
        || trimmed.contains("停止")
        || trimmed.contains("一時停止")
        || trimmed.contains("再開")
        || trimmed.contains("削除")
        || trimmed.contains("変更")
        || trimmed.contains("更新");
    if !action_intent {
        return None;
    }

    // Never turn pure "what is / how to" questions into task proposals.
    if trimmed.contains("教えて") || trimmed.contains("とは") || trimmed.contains("方法") {
        return None;
    }

    let existing = load_definitions(service).unwrap_or_default();
    let matched_task = existing.iter().find(|t| trimmed.contains(&t.name));

    if trimmed.contains("削除") {
        let task = matched_task?;
        return Some(domain::TaskProposal {
            proposal_id: uuid::Uuid::new_v4(),
            action: domain::TaskProposalAction::Delete,
            task_id: Some(task.id),
            name: task.name.clone(),
            ir: None,
            summary: format!("タスク「{}」を削除し、スケジュールと履歴を消去します。", task.name),
        });
    }
    if trimmed.contains("停止") || trimmed.contains("一時停止") {
        let task = matched_task?;
        return Some(domain::TaskProposal {
            proposal_id: uuid::Uuid::new_v4(),
            action: domain::TaskProposalAction::Pause,
            task_id: Some(task.id),
            name: task.name.clone(),
            ir: None,
            summary: format!("タスク「{}」を一時停止します。", task.name),
        });
    }
    if trimmed.contains("再開") {
        let task = matched_task?;
        return Some(domain::TaskProposal {
            proposal_id: uuid::Uuid::new_v4(),
            action: domain::TaskProposalAction::Resume,
            task_id: Some(task.id),
            name: task.name.clone(),
            ir: None,
            summary: format!("タスク「{}」を再開します。", task.name),
        });
    }

    // Build create or update proposal from deterministic parsing of schedule + command/tool.
    let schedule = parse_schedule_from_text(trimmed);
    let device = devices
        .iter()
        .find(|d| trimmed.contains(&d.hostname) || (!d.ip.is_empty() && trimmed.contains(&d.ip)))
        .map(|d| d.hostname.clone());

    let step = if let Some(show_cmd) = extract_show_command(trimmed) {
        let mut s = domain::TaskStep::empty("step-1", domain::TaskTool::NetworkShow);
        s.device = device.clone();
        s.command = Some(show_cmd);
        s
    } else if lower.contains("ping") {
        let host = extract_host_after(trimmed, "ping").unwrap_or_else(|| "1.1.1.1".into());
        let mut s = domain::TaskStep::empty("step-1", domain::TaskTool::SelfNetworkPing);
        s.host = Some(host);
        s.count = Some(4);
        s
    } else if lower.contains("cpu") || trimmed.contains("CPU") {
        let mut s = domain::TaskStep::empty("step-1", domain::TaskTool::GetState);
        s.device = device.clone();
        s.resource = Some("cpu".into());
        s
    } else if trimmed.contains("ルート") || lower.contains("route") {
        let mut s = domain::TaskStep::empty(
            "step-1",
            if device.is_some() {
                domain::TaskTool::FetchRouting
            } else {
                domain::TaskTool::SelfNetworkRoute
            },
        );
        s.device = device.clone();
        s.scope = if device.is_some() {
            None
        } else {
            Some("default".into())
        };
        s
    } else if trimmed.contains("コンフィグ") || lower.contains("config") {
        let mut s = domain::TaskStep::empty("step-1", domain::TaskTool::FetchConfig);
        s.device = device.clone();
        s
    } else {
        return None;
    };

    if step.validate().is_err() {
        return None;
    }

    let notify_enabled = trimmed.contains("通知") || trimmed.contains("アラート");
    let ir = domain::ExecutionIr {
        version: 1,
        schedule: schedule.clone(),
        steps: vec![step.clone()],
        success_rules: vec![domain::SuccessRule::NoError],
        semantic_criterion: None,
        notification: domain::NotificationPolicy {
            enabled: notify_enabled,
            on_failure: true,
            on_condition_match: false,
            message: String::new(),
        },
    };
    ir.validate().ok()?;

    let action = if matched_task.is_some() && (trimmed.contains("変更") || trimmed.contains("更新")) {
        domain::TaskProposalAction::Update
    } else {
        domain::TaskProposalAction::Create
    };
    let target_label = step
        .device
        .as_deref()
        .or(step.host.as_deref())
        .unwrap_or("localhost");
    let cmd_label = step.display_command();
    let name = matched_task
        .map(|t| t.name.clone())
        .unwrap_or_else(|| {
            if cmd_label.contains(target_label) {
                cmd_label
            } else {
                format!("{target_label} {cmd_label}")
            }
        });
    let summary = format!(
        "{}タスク「{}」を提案します。内容を確認して承認してください。",
        if action == domain::TaskProposalAction::Update {
            "更新"
        } else {
            "新規"
        },
        name
    );

    Some(domain::TaskProposal {
        proposal_id: uuid::Uuid::new_v4(),
        action,
        task_id: matched_task.map(|t| t.id),
        name,
        ir: Some(ir),
        summary,
    })
}

fn parse_schedule_from_text(text: &str) -> domain::TaskSchedule {
    domain::parse_schedule_strict(text)
        .unwrap_or(domain::TaskSchedule::Interval { every_seconds: 300 })
}

fn extract_show_command(text: &str) -> Option<String> {
    let lower = text.to_ascii_lowercase();
    let start = lower.find("show ")?;
    let tail = &text[start..];
    let stop_at = tail
        .find(|c| matches!(c, 'を' | 'が' | 'に' | 'で' | 'と' | '、' | '。' | '\n' | '`'))
        .unwrap_or(tail.len());
    let cmd = tail[..stop_at].trim().to_string();
    domain::is_read_only_show_command(&cmd).then_some(cmd)
}

fn extract_host_after(text: &str, keyword: &str) -> Option<String> {
    let lower = text.to_ascii_lowercase();
    let idx = lower.find(keyword)? + keyword.len();
    let tail = text[idx..].trim_start();
    let token: String = tail
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || "._-:%".contains(*c))
        .collect();
    (!token.is_empty()).then_some(token)
}

#[cfg(test)]
mod typed_tests {
    use super::*;
    use crate::api::{Command, Engine, TaskState};
    use crate::event_payload::TaskEventPayload;
    use crate::queries::{Query, QueryResponse};
    use domain::*;

    fn request() -> CreateWatchRequest {
        CreateWatchRequest {
            name: "定期タスク契約".into(),
            ir: ExecutionIr {
                version: 1,
                schedule: TaskSchedule::Interval { every_seconds: 60 },
                steps: vec![TaskStep {
                    id: "s1".into(),
                    tool: TaskTool::NetworkShow,
                    device: Some("router-a".into()),
                    command: Some("show interfaces".into()),
                    resource: None,
                    interface: None,
                    host: None,
                    destination: None,
                    scope: None,
                    count: None,
                    size: None,
                    df: None,
                    port: None,
                    params: None,
                }],
                success_rules: vec![SuccessRule::Contains {
                    step_id: Some("s1".into()),
                    pattern: "up".into(),
                    case_sensitive: false,
                }],
                semantic_criterion: None,
                notification: NotificationPolicy {
                    enabled: true,
                    on_failure: true,
                    on_condition_match: false,
                    message: "異常検知".into(),
                },
            },
        }
    }

    fn wait(engine: &Arc<Engine>, id: &str) -> crate::api::Snapshot {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        loop {
            let snapshot = engine.query(id).unwrap();
            if snapshot.state.is_terminal() {
                return snapshot;
            }
            assert!(std::time::Instant::now() < deadline, "task timed out");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    fn change(engine: &Arc<Engine>, mutation: WatchMutation) -> (String, WatchChangeRecord) {
        let id = engine.submit(Command::MutateWatch { mutation }).unwrap();
        let snapshot = wait(engine, &id);
        assert_eq!(snapshot.state, TaskState::Completed, "{}", snapshot.result);
        assert!(snapshot.result.is_empty());
        let record = snapshot
            .events
            .into_iter()
            .find_map(|e| match e.payload {
                TaskEventPayload::WatchChange { change } => Some(change),
                _ => None,
            })
            .unwrap();
        (id, record)
    }

    fn list(engine: &Arc<Engine>) -> Vec<WatchDefinition> {
        match engine.query_request(Query::LoadWatches).unwrap() {
            QueryResponse::Watches { definitions } => definitions,
            _ => panic!("wrong query response"),
        }
    }

    #[test]
    fn typed_task_mutations_validate_persist_and_reload() {
        let path =
            std::env::temp_dir().join(format!("mikomai-test-task-typed-{}", uuid::Uuid::new_v4()));
        let owner = Arc::new(crate::MikomaiService::at(&path));
        let engine = Arc::new(Engine::new(owner.clone()));
        let reader = Arc::new(Engine::new(Arc::new(crate::MikomaiService::at(&path))));
        assert!(list(&engine).is_empty());
        assert_eq!(
            wait(&engine, &engine.submit(Command::StartWatch).unwrap()).state,
            TaskState::Completed
        );
        let (_, created) = change(&engine, WatchMutation::Create { request: request() });
        let definition = created.definition.unwrap();
        assert_eq!(definition.ir, request().ir);
        assert_eq!(list(&reader), vec![definition.clone()]);
        let id = definition.id.to_string();

        let (_, paused) = change(
            &engine,
            WatchMutation::SetEnabled {
                id: id.clone(),
                enabled: false,
            },
        );
        assert_eq!(paused.definition.unwrap().status, WatchStatus::Paused);

        let (_, resumed) = change(
            &engine,
            WatchMutation::SetEnabled {
                id: id.clone(),
                enabled: true,
            },
        );
        assert_eq!(resumed.definition.unwrap().status, WatchStatus::Enabled);

        let (_, deleted) = change(&engine, WatchMutation::Delete { id });
        assert!(deleted.definition.is_none());
        assert!(list(&reader).is_empty());
        assert_eq!(
            wait(&engine, &engine.submit(Command::StopWatch).unwrap()).state,
            TaskState::Completed
        );
    }

    #[test]
    fn chat_proposal_matches_explicit_task_creation_and_ignores_vlan_questions() {
        let path =
            std::env::temp_dir().join(format!("mikomai-test-task-prop-{}", uuid::Uuid::new_v4()));
        let service = crate::MikomaiService::at(&path);
        let devices = vec![crate::chat_input::RegisteredDevice {
            id: "d1".into(),
            hostname: "router-a".into(),
            ip: "192.0.2.1".into(),
            device_type: "cisco_ios".into(),
        }];
        assert!(maybe_propose_from_chat(&service, "F220のVLAN設定方法を教えて", &devices).is_none());
        let prop = maybe_propose_from_chat(
            &service,
            "毎日 09:30 に router-a で show interfaces を定期実行するタスクを作成して通知して",
            &devices,
        )
        .expect("should propose create task");
        assert_eq!(prop.action, TaskProposalAction::Create);
        let ir = prop.ir.unwrap();
        assert_eq!(
            ir.schedule,
            TaskSchedule::Daily {
                hour: 9,
                minute: 30
            }
        );
        assert!(ir.notification.enabled);
        assert_eq!(ir.steps[0].tool, TaskTool::NetworkShow);
    }
}
