use super::mutations::{WatchChangeRecord, WatchMutation};
use super::{active_runtime_for, domain, start, RunGuard};
use crate::api::TaskContext;
use crate::error::{AppError, AppResult};
use std::sync::{atomic::Ordering, Arc};
use tokio::sync::watch;

pub(super) struct NativeProbe {
    pub(super) decision: crate::llm_runtime::ServiceDecisionPort,
}
impl super::portable::WatchPrimitiveExecutor for NativeProbe {
    fn execute<'a>(
        &'a self,
        step: &'a domain::TaskStep,
    ) -> super::portable::WatchFuture<'a, AppResult<super::portable::StepExecutionOutput>> {
        let step = step.clone();
        Box::pin(async move {
            let context = TaskContext::current()
                .ok_or_else(|| AppError::invalid_state("task context missing"))?;
            let command_label = step.display_command();
            let target_label = step
                .device
                .clone()
                .or_else(|| step.host.clone())
                .unwrap_or_else(|| "localhost".into());
            let service = self.decision.0.clone();
            let output = tokio::task::spawn_blocking(move || {
                context.scope_sync(|| execute_task_step(&service, &step, true))
            })
            .await
            .map_err(|_| AppError::internal("task step worker failed"))??;
            Ok(super::portable::StepExecutionOutput {
                command: command_label,
                target: target_label,
                output,
            })
        })
    }

    fn decision_port(&self) -> Option<&dyn mikomai_core::nev::DecisionPort> {
        Some(&self.decision)
    }
}

pub(crate) fn execute_task_step(
    service: &crate::MikomaiService,
    step: &domain::TaskStep,
    watch_run: bool,
) -> AppResult<String> {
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
    let raw = crate::native_execution::execute_tool_for(
        service,
        tool,
        &target,
        &serde_json::Value::Object(args),
    )?;
    if step.tool == domain::TaskTool::GetState {
        if let (Some(device), Some(resource)) = (step.device.as_deref(), step.resource.as_deref()) {
            if let Some(canonical) = try_canonicalize_watch_state(service, device, resource, &raw) {
                if watch_run {
                    record_watch_fact_best_effort(service, step, &canonical);
                }
                return Ok(canonical);
            }
        }
    }
    if watch_run {
        record_watch_fact_best_effort(service, step, &raw);
    }
    Ok(raw)
}

/// Persist Watch step observations into shared L0/L1 Fact-Intent store (no episodic_cards).
fn record_watch_fact_best_effort(
    service: &crate::MikomaiService,
    step: &domain::TaskStep,
    payload: &str,
) {
    let tool_kind = match step.tool {
        domain::TaskTool::GetState => step.resource.as_deref().unwrap_or("get_state"),
        other => other.wire_name(),
    };
    let device_id = step
        .device
        .as_deref()
        .or(step.host.as_deref())
        .or(Some("localhost"));
    let raw_cmd = step.display_command();
    let payload_owned = if matches!(tool_kind, "self_network_ping" | "ping") {
        crate::agent_executor::ping_fact_payload(device_id, true, payload)
    } else {
        payload.to_owned()
    };
    if let Ok(graph) = crate::runtime_support::portable_graph_for(service) {
        if let Some(port) = graph.fact_intent() {
            let now = chrono::Utc::now().to_rfc3339();
            let watch_run_id = format!(
                "watch-run-{}",
                &uuid::Uuid::new_v4().simple().to_string()[..12]
            );
            let _ = port.create_run(&mikomai_core::domain::fact_intent::RunRecord {
                run_id: watch_run_id.clone(),
                session_id: format!("watch:{}", step.tool.wire_name()),
                user_prompt: format!("[watch] {raw_cmd}"),
                status: mikomai_core::domain::fact_intent::RunStatusKind::Running,
                step_count: 1,
                created_at: now.clone(),
                updated_at: now.clone(),
            });
            let _ = crate::agent_executor::record_fact_observation_best_effort(
                graph.as_ref(),
                tool_kind,
                device_id,
                Some(&raw_cmd),
                &payload_owned,
            );
            let _ = port.update_run_status(
                &watch_run_id,
                mikomai_core::domain::fact_intent::RunStatusKind::Completed,
                1,
                &now,
            );
        }
    }
}

fn try_canonicalize_watch_state(
    service: &crate::MikomaiService,
    device: &str,
    resource: &str,
    raw: &str,
) -> Option<String> {
    let canonicalizer = service.canonicalizer();
    if !canonicalizer.supports_resource(resource) {
        return None;
    }
    let connection = crate::native_execution::connection_for(service, device).ok();
    let device_name = connection
        .as_ref()
        .and_then(|c| c["hostname"].as_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(device);
    let os_type = connection
        .as_ref()
        .and_then(|c| c["deviceType"].as_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("unknown");
    canonicalizer
        .canonicalize_deterministic(raw, resource, device_name, os_type, chrono::Utc::now())
        .ok()
        .flatten()
        .map(|out| out.canonical_json)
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
) -> AppResult<String> {
    let history = crate::audit::agent_history(service, &task_id.to_string())?;
    if history.deterministic_steps.is_empty() {
        return Err(AppError::invalid_input(
            "この履歴からは決定的に再実行できる読み取り専用ステップを抽出できません。",
        ));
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
            return Err(AppError::internal("cancelled"));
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
        let svc_clone = service.clone();
        let result = tokio::task::spawn_blocking(move || {
            if let Some(ctx) = ctx_clone {
                ctx.scope_sync(|| execute_task_step(&svc_clone, &step_clone, false))
            } else {
                execute_task_step(&svc_clone, &step_clone, false)
            }
        })
        .await
        .map_err(|_| AppError::internal("deterministic rerun worker failed"))?;
        let duration_ms = started.elapsed().as_millis() as u64;
        let (output, error, success) = match result {
            Ok(out) => (out, None, true),
            Err(err) => (String::new(), Some(err.to_string()), false),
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
    engine: &Arc<crate::api::Engine>,
    task_id: uuid::Uuid,
    schedule_text: &str,
) -> AppResult<WatchChangeRecord> {
    let service = &engine.service;
    let history = crate::audit::agent_history(service, &task_id.to_string())?;
    if history.deterministic_steps.is_empty() {
        return Err(AppError::internal(
            "この履歴からは定期実行可能な読み取り専用ステップを抽出できません。",
        ));
    }
    let decision = crate::llm_runtime::ServiceDecisionPort(service.clone());
    let schedule = domain::resolve_schedule_with_nev(schedule_text, Some(&decision))?;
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
    let goal_for_parse = if history.initial_prompt.trim().is_empty() {
        name.as_str()
    } else {
        history.initial_prompt.as_str()
    };
    let (sample_outputs, original_answer) =
        crate::history::extract_history_parse_context(&history.events);
    let generated_parse = crate::llm_runtime::generate_task_parse_ir_for(
        service,
        goal_for_parse,
        &history.deterministic_steps,
        &sample_outputs,
        original_answer.as_deref(),
    );
    let (extractors, answer_template) = match generated_parse {
        Some(gen) => (gen.extractors, gen.answer_template),
        None => (Vec::new(), None),
    };
    let ir = domain::ExecutionIr {
        version: 1,
        schedule,
        steps: history.deterministic_steps,
        success_rules: vec![domain::SuccessRule::NoError],
        semantic_criterion: None,
        extractors,
        answer_template,
        notification: domain::NotificationPolicy::default(),
    };
    ir.validate()?;
    let _ = start(engine);
    let record = WatchMutation::Create {
        request: domain::CreateWatchRequest {
            name: name.clone(),
            ir,
        },
    }
    .apply_for(&engine.service)?;
    let registered_name = record
        .definition
        .as_ref()
        .map(|d| d.name.clone())
        .unwrap_or(name);
    crate::audit::record_registered_watch_for(
        &engine.service,
        task_id,
        record.id.clone(),
        registered_name,
    )?;
    Ok(record)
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
        if let Some(answer) = self
            .record
            .as_ref()
            .and_then(|r| r.answer.as_deref())
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            return answer.to_owned();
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
    service: Arc<crate::MikomaiService>,
    watch_id: String,
    cancel: &watch::Receiver<bool>,
) -> AppResult<(WatchRunResult, RunGuard)> {
    let runtime = active_runtime_for(&service)?;
    let task_id = TaskContext::current()
        .ok_or_else(|| AppError::invalid_input("task context missing"))?
        .id;
    runtime
        .jobs
        .lock()
        .map_err(|_| AppError::internal("Task jobs unavailable"))?
        .insert(task_id.clone(), watch_id.clone());
    let guard = RunGuard {
        runtime: runtime.clone(),
        task_id,
    };
    if !runtime.active.load(Ordering::SeqCst) || *cancel.borrow() {
        return Err(AppError::internal("cancelled"));
    }
    let id = uuid::Uuid::parse_str(&watch_id).map_err(|e| AppError::internal(e.to_string()))?;
    let record = runtime
        .service
        .run_now(
            id,
            &NativeProbe {
                decision: crate::llm_runtime::ServiceDecisionPort(service.clone()),
            },
        )
        .await?;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn try_canonicalize_watch_state_extracts_yamaha_system_uptime() {
        let dir = std::env::temp_dir().join(format!("mikomai-watch-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let service =
            crate::MikomaiService::at(dir.join("test.sqlite3")).with_data_dir(dir.clone());
        let raw = "\
NVR510 BootROM Ver. 1.06
NVR510 Rev.15.01.26 (Fri Aug 23 10:36:30 2024)
  main:  NVR510 ver=00 serial=DEMO00001 MAC-Address=00:00:5e:00:53:01 MAC-Address=00:00:5e:00:53:02
CPU:    3%(5sec)   0%(1min)   0%(5min)    メモリ: 20% used
起動時刻: 2025/05/08 15:01:16 +09:00
現在の時刻: 2027/01/02 00:00:10 +09:00
起動からの経過時間: 603日 08:58:54
";
        let canonical = try_canonicalize_watch_state(&service, "edge-gw", "system", raw)
            .expect("canonical json");
        let extractor = domain::OutputExtractor {
            name: "uptime".into(),
            step_id: "step-1".into(),
            label: Some("Uptime".into()),
            ops: vec![domain::ParseOp::JsonField {
                path: "system[0].uptime".into(),
            }],
            default_value: Some("取得できませんでした".into()),
            join_all: false,
        };
        let extracted = domain::run_extractor(&extractor, &canonical);
        let _ = std::fs::remove_dir_all(&dir);
        assert!(extracted.matched);
        assert_eq!(extracted.value, "603日 08:58:54");
    }
}
