//! Scheduled task execution, schedule calculation, deterministic + Nev evaluation, and persistence.
//!
//! The host owns the Tokio runtime and supplies step execution and optional
//! Nev decision adapters. This module persists task definitions and run
//! history through the host's canonical store and never creates a runtime.

use crate::error::{AdapterError, AdapterResult};
use chrono::{DateTime, Datelike, Local, NaiveTime, TimeZone, Utc};
use mikomai_core::nev::DecisionPort;
use std::{
    collections::{HashMap, HashSet},
    future::Future,
    pin::Pin,
    sync::{Arc, Mutex},
    time::Instant,
};
use uuid::Uuid;

const MAX_RUN_HISTORY: usize = 256;

pub type WatchFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

pub use mikomai_core::watch::*;

pub struct StepExecutionOutput {
    pub command: String,
    pub target: String,
    pub output: String,
}

pub trait WatchPrimitiveExecutor: Send + Sync {
    fn execute<'a>(
        &'a self,
        step: &'a TaskStep,
    ) -> WatchFuture<'a, AdapterResult<StepExecutionOutput>>;

    fn decision_port(&self) -> Option<&dyn DecisionPort> {
        None
    }
}

#[derive(Default)]
struct WatchStore {
    watches: Vec<WatchDefinition>,
    next_due: HashMap<Uuid, DateTime<Utc>>,
    running: HashSet<Uuid>,
}

type WatchPersistence = dyn Fn(&[WatchDefinition]) -> AdapterResult<()> + Send + Sync;

pub struct PortableWatchService {
    persist: Arc<WatchPersistence>,
    store: Mutex<WatchStore>,
}

impl PortableWatchService {
    /// Load validated definitions from the host's canonical store.
    pub fn with_store(
        watches: Vec<WatchDefinition>,
        persist: Arc<WatchPersistence>,
    ) -> AdapterResult<Self> {
        for watch in &watches {
            watch.ir.validate().map_err(AdapterError::invalid_input)?;
        }
        Ok(Self {
            persist,
            store: Mutex::new(WatchStore {
                watches,
                ..WatchStore::default()
            }),
        })
    }

    pub fn list(&self) -> AdapterResult<Vec<WatchDefinition>> {
        Ok(self.lock()?.watches.clone())
    }

    pub fn get(&self, id: Uuid) -> AdapterResult<WatchDefinition> {
        self.lock()?
            .watches
            .iter()
            .find(|watch| watch.id == id)
            .cloned()
            .ok_or_else(|| AdapterError::not_found("Task was not found"))
    }

    pub fn create(&self, request: CreateWatchRequest) -> AdapterResult<WatchDefinition> {
        if request.name.trim().is_empty() {
            return Err(AdapterError::invalid_input("Task name is required"));
        }
        request.ir.validate().map_err(AdapterError::invalid_input)?;
        let watch = WatchDefinition {
            id: Uuid::new_v4(),
            name: request.name,
            status: WatchStatus::Enabled,
            ir: request.ir,
            created_at: Utc::now(),
            last_run_at: None,
            last_error: None,
            unread_notifications: 0,
            history: Vec::new(),
        };
        self.mutate(|store| store.watches.push(watch.clone()))?;
        Ok(watch)
    }

    pub fn update(&self, id: Uuid, request: UpdateWatchRequest) -> AdapterResult<WatchDefinition> {
        if request.name.trim().is_empty() {
            return Err(AdapterError::invalid_input("Task name is required"));
        }
        request.ir.validate().map_err(AdapterError::invalid_input)?;
        let mut updated = None;
        self.mutate(|store| {
            if let Some(watch) = store.watches.iter_mut().find(|watch| watch.id == id) {
                watch.name = request.name;
                watch.ir = request.ir;
                updated = Some(watch.clone());
                store.next_due.remove(&id);
            }
        })?;
        updated.ok_or_else(|| AdapterError::not_found("Task was not found"))
    }

    pub fn enable(&self, id: Uuid) -> AdapterResult<WatchDefinition> {
        self.set_status(id, WatchStatus::Enabled)
    }

    pub fn disable(&self, id: Uuid) -> AdapterResult<WatchDefinition> {
        self.set_status(id, WatchStatus::Paused)
    }

    pub fn delete(&self, id: Uuid) -> AdapterResult<()> {
        let mut removed = false;
        self.mutate(|store| {
            let before = store.watches.len();
            store.watches.retain(|watch| watch.id != id);
            removed = store.watches.len() != before;
            store.next_due.remove(&id);
        })?;
        if removed {
            Ok(())
        } else {
            Err(AdapterError::not_found("Task was not found"))
        }
    }

    pub fn delete_run(&self, task_id: Uuid, run_id: Uuid) -> AdapterResult<WatchDefinition> {
        let mut updated = None;
        let mut found_run = false;
        self.mutate(|store| {
            if let Some(watch) = store.watches.iter_mut().find(|watch| watch.id == task_id) {
                let before = watch.history.len();
                watch.history.retain(|r| r.run_id != run_id);
                found_run = watch.history.len() != before;
                watch.last_run_at = watch.history.last().map(|r| r.completed_at);
                watch.last_error = watch.history.last().and_then(|r| r.error.clone());
                updated = Some(watch.clone());
            }
        })?;
        let Some(def) = updated else {
            return Err(AdapterError::not_found("Task was not found"));
        };
        if !found_run {
            return Err(AdapterError::not_found("Task run record was not found"));
        }
        Ok(def)
    }

    pub fn clear_unread(&self, task_id: Uuid) -> AdapterResult<WatchDefinition> {
        let mut updated = None;
        self.mutate(|store| {
            if let Some(watch) = store.watches.iter_mut().find(|watch| watch.id == task_id) {
                watch.unread_notifications = 0;
                updated = Some(watch.clone());
            }
        })?;
        updated.ok_or_else(|| AdapterError::not_found("Task was not found"))
    }

    /// Run one enabled task immediately (used by the scheduler and tests).
    pub async fn run_now(
        &self,
        id: Uuid,
        executor: &dyn WatchPrimitiveExecutor,
    ) -> AdapterResult<Option<WatchRunRecord>> {
        self.run_one(id, executor).await
    }

    /// Arm and advance due times; the application submits each run as a task.
    pub fn due_at(&self, now: DateTime<Utc>) -> AdapterResult<Vec<Uuid>> {
        let mut store = self.lock()?;
        let enabled: Vec<(Uuid, TaskSchedule)> = store
            .watches
            .iter()
            .filter(|watch| watch.status == WatchStatus::Enabled)
            .map(|watch| (watch.id, watch.ir.schedule.clone()))
            .collect();
        let mut due = Vec::new();
        for (id, schedule) in enabled {
            if let TaskSchedule::Once { run_at } = schedule {
                store.next_due.entry(id).or_insert(run_at);
                if let Some(&next) = store.next_due.get(&id) {
                    if next <= now {
                        due.push(id);
                        store.next_due.remove(&id);
                    }
                }
                continue;
            }
            let next = store
                .next_due
                .entry(id)
                .or_insert_with(|| next_occurrence_after(&schedule, now));
            if *next <= now {
                due.push(id);
                *next = next_occurrence_after(&schedule, now);
            }
        }
        Ok(due)
    }

    fn set_status(&self, id: Uuid, status: WatchStatus) -> AdapterResult<WatchDefinition> {
        let mut updated = None;
        self.mutate(|store| {
            if let Some(watch) = store.watches.iter_mut().find(|watch| watch.id == id) {
                watch.status = status;
                updated = Some(watch.clone());
                store.next_due.remove(&id);
            }
        })?;
        updated.ok_or_else(|| AdapterError::not_found("Task was not found"))
    }

    async fn run_one(
        &self,
        id: Uuid,
        executor: &dyn WatchPrimitiveExecutor,
    ) -> AdapterResult<Option<WatchRunRecord>> {
        let watch = {
            let mut store = self.lock()?;
            let Some(watch) = store.watches.iter().find(|watch| watch.id == id).cloned() else {
                return Err(AdapterError::not_found("Task was not found"));
            };
            if watch.status != WatchStatus::Enabled || !store.running.insert(id) {
                return Ok(None);
            }
            watch
        };

        let started_at = Utc::now();
        let record = execute_task(&watch, executor, started_at).await;
        let is_one_shot = watch.ir.schedule.is_one_shot();
        let notification_count = record.notifications.len() as u32;

        let save_result = self.mutate(|store| {
            store.running.remove(&id);
            if let Some(saved) = store.watches.iter_mut().find(|saved| saved.id == id) {
                saved.last_run_at = Some(record.completed_at);
                saved.last_error = record.error.clone();
                saved.unread_notifications = saved
                    .unread_notifications
                    .saturating_add(notification_count);
                if is_one_shot {
                    saved.status = WatchStatus::Completed;
                    store.next_due.remove(&id);
                }
                saved.history.push(record.clone());
                if saved.history.len() > MAX_RUN_HISTORY {
                    let remove = saved.history.len() - MAX_RUN_HISTORY;
                    saved.history.drain(..remove);
                }
            }
        });
        save_result?;
        Ok(Some(record))
    }

    fn mutate(&self, update: impl FnOnce(&mut WatchStore)) -> AdapterResult<()> {
        let mut store = self.lock()?;
        let previous = store.watches.clone();
        let previous_due = store.next_due.clone();
        update(&mut store);
        if let Err(error) = (self.persist)(&store.watches) {
            store.watches = previous;
            store.next_due = previous_due;
            return Err(error);
        }
        Ok(())
    }

    fn lock(&self) -> AdapterResult<std::sync::MutexGuard<'_, WatchStore>> {
        self.store
            .lock()
            .map_err(|_| AdapterError::lock_poisoned("Task service state is unavailable"))
    }
}

pub fn next_occurrence_after(schedule: &TaskSchedule, now: DateTime<Utc>) -> DateTime<Utc> {
    match schedule {
        TaskSchedule::Interval { every_seconds } => {
            next_boundary_after(now, (*every_seconds).max(1))
        }
        TaskSchedule::Daily { hour, minute } => next_daily_after(now, *hour, *minute),
        TaskSchedule::Weekly {
            weekdays,
            hour,
            minute,
        } => next_weekly_after(now, weekdays, *hour, *minute),
        TaskSchedule::Once { run_at } => *run_at,
    }
}

fn next_boundary_after(now: DateTime<Utc>, seconds: u64) -> DateTime<Utc> {
    let interval = i64::try_from(seconds).unwrap_or(i64::MAX);
    let timestamp = now.timestamp();
    let next = timestamp
        .div_euclid(interval)
        .saturating_add(1)
        .saturating_mul(interval);
    Utc.timestamp_opt(next, 0)
        .single()
        .unwrap_or(now + chrono::Duration::seconds(interval))
}

fn next_daily_after(now: DateTime<Utc>, hour: u8, minute: u8) -> DateTime<Utc> {
    let local_now = now.with_timezone(&Local);
    let time = NaiveTime::from_hms_opt(hour as u32, minute as u32, 0).unwrap_or(NaiveTime::MIN);
    let mut date = local_now.date_naive();
    for _ in 0..8 {
        if let Some(candidate) = local_datetime_utc(date, time) {
            if candidate > now {
                return candidate;
            }
        }
        date = date.succ_opt().unwrap_or(date);
    }
    now + chrono::Duration::days(1)
}

fn next_weekly_after(now: DateTime<Utc>, weekdays: &[u8], hour: u8, minute: u8) -> DateTime<Utc> {
    let local_now = now.with_timezone(&Local);
    let time = NaiveTime::from_hms_opt(hour as u32, minute as u32, 0).unwrap_or(NaiveTime::MIN);
    let mut date = local_now.date_naive();
    for _ in 0..14 {
        let wd = date.weekday().num_days_from_sunday() as u8;
        if weekdays.contains(&wd) {
            if let Some(candidate) = local_datetime_utc(date, time) {
                if candidate > now {
                    return candidate;
                }
            }
        }
        date = date.succ_opt().unwrap_or(date);
    }
    now + chrono::Duration::days(7)
}

fn local_datetime_utc(date: chrono::NaiveDate, time: NaiveTime) -> Option<DateTime<Utc>> {
    let naive = date.and_time(time);
    Local
        .from_local_datetime(&naive)
        .earliest()
        .map(|dt| dt.with_timezone(&Utc))
}

async fn execute_task(
    watch: &WatchDefinition,
    executor: &dyn WatchPrimitiveExecutor,
    started_at: DateTime<Utc>,
) -> WatchRunRecord {
    let mut step_records = Vec::with_capacity(watch.ir.steps.len());
    for step in &watch.ir.steps {
        let t0 = Instant::now();
        let default_target = step
            .device
            .clone()
            .or_else(|| step.host.clone())
            .unwrap_or_else(|| "localhost".into());
        let default_cmd = step.display_command();
        match executor.execute(step).await {
            Ok(out) => {
                step_records.push(StepRunRecord {
                    step_id: step.id.clone(),
                    tool: step.tool,
                    target: out.target,
                    command: out.command,
                    output: out.output,
                    error: None,
                    duration_ms: t0.elapsed().as_millis() as u64,
                });
            }
            Err(err) => {
                let err_msg = err.to_string();
                let is_cancelled =
                    err_msg.eq_ignore_ascii_case("cancelled") || err_msg.contains("中止しました");
                step_records.push(StepRunRecord {
                    step_id: step.id.clone(),
                    tool: step.tool,
                    target: default_target,
                    command: default_cmd,
                    output: String::new(),
                    error: Some(err_msg.clone()),
                    duration_ms: t0.elapsed().as_millis() as u64,
                });
                if is_cancelled {
                    let completed_at = Utc::now();
                    return WatchRunRecord {
                        run_id: Uuid::new_v4(),
                        started_at,
                        completed_at,
                        outcome: RunOutcome::Cancelled,
                        judgment_source: JudgmentSource::Deterministic,
                        confidence: None,
                        judgment_reason: "実行がキャンセルされました".into(),
                        answer: None,
                        extracted_values: Vec::new(),
                        steps: step_records,
                        notifications: Vec::new(),
                        error: Some(err_msg),
                    };
                }
            }
        }
    }

    let (outcome, judgment_source, confidence, judgment_reason, condition_matched) =
        match evaluate_deterministic(&watch.ir, &step_records) {
            DeterministicEvaluation::Decided {
                outcome,
                condition_matched,
                reason,
            } => (
                outcome,
                JudgmentSource::Deterministic,
                None,
                reason,
                condition_matched,
            ),
            DeterministicEvaluation::NeedsNev {
                reason: fallback_reason,
            } => {
                let criterion = watch
                    .ir
                    .semantic_criterion
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or(&fallback_reason);
                if let Some(port) = executor.decision_port() {
                    let threshold = nev_task_threshold();
                    let question = task_judgment_question(criterion, &step_records);
                    match port.score_choice(&question, threshold) {
                        Ok(decision) => {
                            let (outcome, matched) = if decision.meets(threshold) {
                                match decision.selected_label.as_str() {
                                    "succeeded" => (RunOutcome::Succeeded, true),
                                    "failed" => (RunOutcome::Failed, false),
                                    _ => (RunOutcome::Indeterminate, false),
                                }
                            } else {
                                (RunOutcome::Indeterminate, false)
                            };
                            let msg = format!(
                                "Nev判定: {} (信頼度 {:.0}% / しきい値 {:.0}%)",
                                decision.selected_label,
                                decision.confidence * 100.0,
                                threshold * 100.0
                            );
                            (
                                outcome,
                                JudgmentSource::Nev,
                                Some(decision.confidence),
                                msg,
                                matched,
                            )
                        }
                        Err(e) => (
                            RunOutcome::Indeterminate,
                            JudgmentSource::Nev,
                            None,
                            format!("Nev判定を実行できませんでした: {e}"),
                            false,
                        ),
                    }
                } else {
                    (
                        RunOutcome::Indeterminate,
                        JudgmentSource::Nev,
                        None,
                        format!("Nev判定が利用できないため要確認 ({fallback_reason})"),
                        false,
                    )
                }
            }
        };

    let (extracted_values, answer) = if step_records.iter().any(|s| s.error.is_some()) {
        (Vec::new(), None)
    } else {
        evaluate_extractors(&watch.ir, &step_records)
    };

    let mut notifications = Vec::new();
    let policy = &watch.ir.notification;
    if policy.enabled {
        let should_notify = (policy.on_failure
            && matches!(outcome, RunOutcome::Failed | RunOutcome::Indeterminate))
            || (policy.on_condition_match && condition_matched);
        if should_notify {
            let msg = if policy.message.trim().is_empty() {
                format!(
                    "{}: {}",
                    watch.name,
                    answer.as_deref().unwrap_or(&judgment_reason)
                )
            } else {
                policy.message.clone()
            };
            notifications.push(WatchNotification {
                watch_id: watch.id,
                message: msg,
                emitted_at: Utc::now(),
            });
        }
    }

    let error = match outcome {
        RunOutcome::Failed => Some(
            step_records
                .iter()
                .find_map(|s| s.error.clone())
                .unwrap_or_else(|| judgment_reason.clone()),
        ),
        RunOutcome::Cancelled => Some(judgment_reason.clone()),
        RunOutcome::Succeeded | RunOutcome::Indeterminate => None,
    };

    WatchRunRecord {
        run_id: Uuid::new_v4(),
        started_at,
        completed_at: Utc::now(),
        outcome,
        judgment_source,
        confidence,
        judgment_reason,
        answer,
        extracted_values,
        steps: step_records,
        notifications,
        error,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mikomai_core::nev::{ChoiceDecision, ChoiceQuestion, ChoiceScore};
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[derive(Clone, Default)]
    struct TestStore(Arc<Mutex<Vec<WatchDefinition>>>);

    impl TestStore {
        fn service(&self) -> PortableWatchService {
            let saved = self.0.lock().unwrap().clone();
            let store = self.clone();
            PortableWatchService::with_store(
                saved,
                Arc::new(move |watches| {
                    *store.0.lock().unwrap() = watches.to_vec();
                    Ok(())
                }),
            )
            .unwrap()
        }
    }

    struct MockExecutor {
        outputs: Vec<AdapterResult<String>>,
        calls: AtomicUsize,
        nev_label: Option<&'static str>,
        nev_confidence: f32,
    }

    struct MockNev {
        label: &'static str,
        confidence: f32,
    }

    impl DecisionPort for MockNev {
        fn score_choice(
            &self,
            question: &ChoiceQuestion,
            _threshold: f32,
        ) -> mikomai_core::error::CoreResult<ChoiceDecision> {
            Ok(ChoiceDecision {
                task: question.task.into(),
                selected_key: "A".into(),
                selected_label: self.label.into(),
                confidence: self.confidence,
                scores: vec![ChoiceScore {
                    key: "A".into(),
                    label: self.label.into(),
                    probability: self.confidence,
                    raw_logit: None,
                }],
                backend: "mock".into(),
                elapsed_ms: 1,
            })
        }

        fn extract_structured(
            &self,
            _task: &str,
            _prompt: &str,
            _grammar: &str,
            _schema: &serde_json::Value,
        ) -> mikomai_core::error::CoreResult<String> {
            Err(mikomai_core::error::CoreError::unsupported("unused"))
        }
    }

    impl WatchPrimitiveExecutor for MockExecutor {
        fn execute<'a>(
            &'a self,
            step: &'a TaskStep,
        ) -> WatchFuture<'a, AdapterResult<StepExecutionOutput>> {
            let idx = self.calls.fetch_add(1, Ordering::SeqCst);
            let result = self.outputs.get(idx).cloned().unwrap_or(Ok(String::new()));
            let command = step.display_command();
            let target = step.device.clone().unwrap_or_else(|| "localhost".into());
            Box::pin(async move {
                result.map(|output| StepExecutionOutput {
                    command,
                    target,
                    output,
                })
            })
        }

        fn decision_port(&self) -> Option<&dyn DecisionPort> {
            self.nev_label.map(|label| {
                Box::leak(Box::new(MockNev {
                    label,
                    confidence: self.nev_confidence,
                })) as &dyn DecisionPort
            })
        }
    }

    fn base_request(schedule: TaskSchedule) -> CreateWatchRequest {
        CreateWatchRequest {
            name: "インターフェース確認".into(),
            ir: ExecutionIr {
                version: 1,
                schedule,
                steps: vec![TaskStep {
                    id: "s1".into(),
                    tool: TaskTool::NetworkShow,
                    device: Some("rt01".into()),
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
                extractors: Vec::new(),
                answer_template: None,
                notification: NotificationPolicy {
                    enabled: true,
                    on_failure: true,
                    on_condition_match: false,
                    message: "インターフェース異常".into(),
                },
            },
        }
    }

    #[test]
    fn runs_deterministic_and_deletes_individual_run_records() {
        let store = TestStore::default();
        let service = store.service();
        let created = service
            .create(base_request(TaskSchedule::Interval { every_seconds: 60 }))
            .unwrap();
        let rt = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let ok_exec = MockExecutor {
            outputs: vec![Ok("Gi0/1 is up".into())],
            calls: AtomicUsize::new(0),
            nev_label: None,
            nev_confidence: 0.0,
        };
        let r1 = rt
            .block_on(service.run_now(created.id, &ok_exec))
            .unwrap()
            .unwrap();
        assert_eq!(r1.outcome, RunOutcome::Succeeded);
        assert_eq!(r1.judgment_source, JudgmentSource::Deterministic);
        assert!(r1.notifications.is_empty());

        let fail_exec = MockExecutor {
            outputs: vec![Ok("Gi0/1 is down".into())],
            calls: AtomicUsize::new(0),
            nev_label: None,
            nev_confidence: 0.0,
        };
        let r2 = rt
            .block_on(service.run_now(created.id, &fail_exec))
            .unwrap()
            .unwrap();
        assert_eq!(r2.outcome, RunOutcome::Failed);
        assert_eq!(r2.notifications.len(), 1);
        assert_eq!(service.get(created.id).unwrap().unread_notifications, 1);

        let after_delete = service.delete_run(created.id, r1.run_id).unwrap();
        assert_eq!(after_delete.history.len(), 1);
        assert_eq!(after_delete.history[0].run_id, r2.run_id);

        let cleared = service.clear_unread(created.id).unwrap();
        assert_eq!(cleared.unread_notifications, 0);
    }

    #[test]
    fn falls_back_to_nev_and_marks_low_confidence_indeterminate() {
        let store = TestStore::default();
        let service = store.service();
        let mut req = base_request(TaskSchedule::Interval { every_seconds: 60 });
        req.ir.success_rules.clear();
        req.ir.semantic_criterion = Some("リンクが安定していること".into());
        let created = service.create(req).unwrap();
        let rt = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();

        let confident_exec = MockExecutor {
            outputs: vec![Ok("Gi0/1 flaps: 0, crc: 0".into())],
            calls: AtomicUsize::new(0),
            nev_label: Some("succeeded"),
            nev_confidence: 0.91,
        };
        let r1 = rt
            .block_on(service.run_now(created.id, &confident_exec))
            .unwrap()
            .unwrap();
        assert_eq!(r1.outcome, RunOutcome::Succeeded);
        assert_eq!(r1.judgment_source, JudgmentSource::Nev);
        assert_eq!(r1.confidence, Some(0.91));

        let low_exec = MockExecutor {
            outputs: vec![Ok("ambiguous".into())],
            calls: AtomicUsize::new(0),
            nev_label: Some("failed"),
            nev_confidence: 0.42,
        };
        let r2 = rt
            .block_on(service.run_now(created.id, &low_exec))
            .unwrap()
            .unwrap();
        assert_eq!(r2.outcome, RunOutcome::Indeterminate);
        assert_eq!(r2.judgment_source, JudgmentSource::Nev);
    }

    #[test]
    fn one_shot_task_transitions_to_completed_after_run() {
        let store = TestStore::default();
        let service = store.service();
        let run_at = Utc::now() - chrono::Duration::seconds(5);
        let created = service
            .create(base_request(TaskSchedule::Once { run_at }))
            .unwrap();
        let due = service.due_at(Utc::now()).unwrap();
        assert_eq!(due, vec![created.id]);

        let rt = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let exec = MockExecutor {
            outputs: vec![Ok("Gi0/1 is up".into())],
            calls: AtomicUsize::new(0),
            nev_label: None,
            nev_confidence: 0.0,
        };
        let record = rt.block_on(service.run_now(created.id, &exec)).unwrap();
        assert!(record.is_some());
        assert_eq!(
            service.get(created.id).unwrap().status,
            WatchStatus::Completed
        );
        assert!(service.due_at(Utc::now()).unwrap().is_empty());
    }

    #[test]
    fn runs_parse_ir_and_populates_answer_extracted_values_and_notification() {
        let store = TestStore::default();
        let service = store.service();
        let mut req = base_request(TaskSchedule::Interval { every_seconds: 60 });
        req.name = "NakaokuGW ARP 確認".into();
        req.ir.steps[0].id = "step-1".into();
        req.ir.steps[0].tool = TaskTool::GetState;
        req.ir.steps[0].command = None;
        req.ir.steps[0].resource = Some("arp".into());
        req.ir.success_rules = vec![SuccessRule::NoError];
        req.ir.extractors = vec![
            OutputExtractor {
                name: "found".into(),
                step_id: "step-1".into(),
                label: Some("有無".into()),
                ops: vec![
                    ParseOp::Grep {
                        pattern: "1c:7c:98:eb:49:f0".into(),
                        case_sensitive: false,
                        regex: false,
                        invert: false,
                    },
                    ParseOp::Exists {
                        true_value: Some("あります".into()),
                        false_value: Some("ありません".into()),
                    },
                ],
                default_value: None,
                join_all: false,
            },
            OutputExtractor {
                name: "ip".into(),
                step_id: "step-1".into(),
                label: Some("IP".into()),
                ops: vec![
                    ParseOp::Grep {
                        pattern: "1c:7c:98:eb:49:f0".into(),
                        case_sensitive: false,
                        regex: false,
                        invert: false,
                    },
                    ParseOp::Field {
                        delimiter: None,
                        index: 1,
                    },
                ],
                default_value: Some("なし".into()),
                join_all: false,
            },
        ];
        req.ir.answer_template = Some("1c:7c:98:eb:49:f0 は{{found}}（IP: {{ip}}）".into());
        req.ir.notification = NotificationPolicy {
            enabled: true,
            on_failure: true,
            on_condition_match: true,
            message: String::new(),
        };
        let created = service.create(req).unwrap();
        let rt = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let exec = MockExecutor {
            outputs: vec![Ok(
                "Internet 192.168.10.25 4 1c:7c:98:eb:49:f0 ARPA LAN1".into()
            )],
            calls: AtomicUsize::new(0),
            nev_label: None,
            nev_confidence: 0.0,
        };
        let record = rt
            .block_on(service.run_now(created.id, &exec))
            .unwrap()
            .unwrap();
        assert_eq!(record.outcome, RunOutcome::Succeeded);
        assert_eq!(
            record.answer.as_deref(),
            Some("1c:7c:98:eb:49:f0 はあります（IP: 192.168.10.25）")
        );
        assert_eq!(record.extracted_values.len(), 2);
        assert_eq!(record.extracted_values[0].value, "あります");
        assert_eq!(record.extracted_values[1].value, "192.168.10.25");
        assert_eq!(record.notifications.len(), 1);
        assert_eq!(
            record.notifications[0].message,
            "NakaokuGW ARP 確認: 1c:7c:98:eb:49:f0 はあります（IP: 192.168.10.25）"
        );
    }
}
