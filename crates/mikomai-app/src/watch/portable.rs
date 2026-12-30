#![allow(dead_code)]
//! Scheduled task execution, schedule calculation, deterministic + Nev evaluation, and persistence.
//!
//! The host owns the Tokio runtime and supplies step execution and optional
//! Nev decision adapters. This module persists task definitions and run
//! history through the host's canonical store and never creates a runtime.

use crate::error::{AppError, AppResult};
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
    fn execute<'a>(&'a self, step: &'a TaskStep)
        -> WatchFuture<'a, AppResult<StepExecutionOutput>>;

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

type WatchPersistence = dyn Fn(&[WatchDefinition]) -> AppResult<()> + Send + Sync;

pub struct PortableWatchService {
    persist: Arc<WatchPersistence>,
    store: Mutex<WatchStore>,
}

impl PortableWatchService {
    /// Load validated definitions from the host's canonical store.
    pub fn with_store(
        watches: Vec<WatchDefinition>,
        persist: Arc<WatchPersistence>,
    ) -> AppResult<Self> {
        for watch in &watches {
            watch.ir.validate().map_err(AppError::invalid_input)?;
        }
        Ok(Self {
            persist,
            store: Mutex::new(WatchStore {
                watches,
                ..WatchStore::default()
            }),
        })
    }

    pub fn list(&self) -> AppResult<Vec<WatchDefinition>> {
        Ok(self.lock()?.watches.clone())
    }

    pub fn get(&self, id: Uuid) -> AppResult<WatchDefinition> {
        self.lock()?
            .watches
            .iter()
            .find(|watch| watch.id == id)
            .cloned()
            .ok_or_else(|| AppError::not_found("Task was not found"))
    }

    pub fn create(&self, request: CreateWatchRequest) -> AppResult<WatchDefinition> {
        if request.name.trim().is_empty() {
            return Err(AppError::invalid_input("Task name is required"));
        }
        request.ir.validate().map_err(AppError::invalid_input)?;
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

    pub fn update(&self, id: Uuid, request: UpdateWatchRequest) -> AppResult<WatchDefinition> {
        if request.name.trim().is_empty() {
            return Err(AppError::invalid_input("Task name is required"));
        }
        request.ir.validate().map_err(AppError::invalid_input)?;
        let mut updated = None;
        self.mutate(|store| {
            if let Some(watch) = store.watches.iter_mut().find(|watch| watch.id == id) {
                watch.name = request.name;
                watch.ir = request.ir;
                updated = Some(watch.clone());
                store.next_due.remove(&id);
            }
        })?;
        updated.ok_or_else(|| AppError::not_found("Task was not found"))
    }

    pub fn enable(&self, id: Uuid) -> AppResult<WatchDefinition> {
        self.set_status(id, WatchStatus::Enabled)
    }

    pub fn disable(&self, id: Uuid) -> AppResult<WatchDefinition> {
        self.set_status(id, WatchStatus::Paused)
    }

    pub fn delete(&self, id: Uuid) -> AppResult<()> {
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
            Err(AppError::not_found("Task was not found"))
        }
    }

    pub fn delete_run(&self, task_id: Uuid, run_id: Uuid) -> AppResult<WatchDefinition> {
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
            return Err(AppError::not_found("Task was not found"));
        };
        if !found_run {
            return Err(AppError::not_found("Task run record was not found"));
        }
        Ok(def)
    }

    pub fn clear_unread(&self, task_id: Uuid) -> AppResult<WatchDefinition> {
        let mut updated = None;
        self.mutate(|store| {
            if let Some(watch) = store.watches.iter_mut().find(|watch| watch.id == task_id) {
                watch.unread_notifications = 0;
                updated = Some(watch.clone());
            }
        })?;
        updated.ok_or_else(|| AppError::not_found("Task was not found"))
    }

    /// Run one enabled task immediately (used by the scheduler and tests).
    pub async fn run_now(
        &self,
        id: Uuid,
        executor: &dyn WatchPrimitiveExecutor,
    ) -> AppResult<Option<WatchRunRecord>> {
        self.run_one(id, executor).await
    }

    /// Arm and advance due times; the application submits each run as a task.
    pub fn due_at(&self, now: DateTime<Utc>) -> AppResult<Vec<Uuid>> {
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

    fn set_status(&self, id: Uuid, status: WatchStatus) -> AppResult<WatchDefinition> {
        let mut updated = None;
        self.mutate(|store| {
            if let Some(watch) = store.watches.iter_mut().find(|watch| watch.id == id) {
                watch.status = status;
                updated = Some(watch.clone());
                store.next_due.remove(&id);
            }
        })?;
        updated.ok_or_else(|| AppError::not_found("Task was not found"))
    }

    async fn run_one(
        &self,
        id: Uuid,
        executor: &dyn WatchPrimitiveExecutor,
    ) -> AppResult<Option<WatchRunRecord>> {
        let watch = {
            let mut store = self.lock()?;
            let Some(watch) = store.watches.iter().find(|watch| watch.id == id).cloned() else {
                return Err(AppError::not_found("Task was not found"));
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

    fn mutate(&self, update: impl FnOnce(&mut WatchStore)) -> AppResult<()> {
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

    fn lock(&self) -> AppResult<std::sync::MutexGuard<'_, WatchStore>> {
        self.store
            .lock()
            .map_err(|_| AppError::internal("Task service state is unavailable"))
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
