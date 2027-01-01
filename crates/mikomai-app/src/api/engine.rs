//! Engine task registry, event journaling, submission, and device-lock waiting.
use super::context::TaskContext;
use super::types::{Command, EventListener, Snapshot, TaskEvent, TaskState};
use crate::error::AppError;
use crate::error::AppResult;
use crate::event_kind::TaskEventKind;
use crate::event_payload::TaskEventPayload;
use crate::scheduling::TaskScheduler;
use serde_json::json;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio::sync::watch;

pub(super) struct Task {
    pub(super) snapshot: Snapshot,
    pub(super) cancel: watch::Sender<bool>,
    pub(super) resume: watch::Sender<u64>,
}
pub struct Engine {
    pub(crate) service: Arc<crate::MikomaiService>,
    pub(super) tasks: Mutex<HashMap<String, Task>>,
    listeners: Mutex<Vec<Arc<dyn EventListener>>>,
    pub(crate) scheduler: TaskScheduler,
}
impl Default for Engine {
    fn default() -> Self {
        Self::new(Arc::new(crate::MikomaiService::new()))
    }
}
impl Engine {
    pub fn new(service: Arc<crate::MikomaiService>) -> Self {
        Self {
            service,
            tasks: Mutex::new(HashMap::new()),
            listeners: Mutex::new(Vec::new()),
            scheduler: TaskScheduler::default(),
        }
    }
    pub fn service(&self) -> &Arc<crate::MikomaiService> {
        &self.service
    }
    /// Enter a service-owned context while compatibility callbacks are migrated.
    pub fn with_scope<T>(self: &Arc<Self>, job: impl FnOnce() -> T) -> T {
        let (keep, cancel) = watch::channel(false);
        TaskContext {
            id: String::new(),
            cancel,
            engine: self.clone(),
            slot: None,
            _cancel_owner: Some(Arc::new(keep)),
        }
        .scope_sync(job)
    }
    pub async fn with_async_scope<F: std::future::Future>(
        self: &Arc<Self>,
        future: F,
    ) -> F::Output {
        let (keep, cancel) = watch::channel(false);
        TaskContext {
            id: String::new(),
            cancel,
            engine: self.clone(),
            slot: None,
            _cancel_owner: Some(Arc::new(keep)),
        }
        .scope(future)
        .await
    }
    pub fn shutdown(&self) {
        if let Ok(tasks) = self.tasks.lock() {
            for task in tasks.values() {
                task.cancel.send_replace(true);
            }
        }
        if let Ok(mut listeners) = self.listeners.lock() {
            listeners.clear();
        }
        if let Some(state) = self.service.watch_runtime.get() {
            if let Ok(mut state) = state.lock() {
                state.take();
            }
        }
    }
    /// Journal a CLI controller's events through the same durable TaskEvent store.
    pub fn trace_event(
        &self,
        id: &str,
        kind: TaskEventKind,
        payload: TaskEventPayload,
    ) -> AppResult<TaskEvent> {
        if !self
            .tasks
            .lock()
            .map_err(|_| AppError::internal("task state unavailable"))?
            .contains_key(id)
        {
            let (cancel, _) = watch::channel(false);
            let (resume, _) = watch::channel(0);
            self.tasks
                .lock()
                .map_err(|_| AppError::internal("task state unavailable"))?
                .insert(
                    id.into(),
                    Task {
                        snapshot: Snapshot {
                            task_id: id.into(),
                            state: TaskState::Running,
                            seq: 0,
                            result: String::new(),
                            events: Vec::new(),
                        },
                        cancel,
                        resume,
                    },
                );
        }
        self.event_payload(id, kind, payload)?;
        Ok(self
            .query(id)?
            .events
            .last()
            .ok_or_else(|| AppError::invalid_input("missing event"))?
            .clone())
    }
    pub fn subscribe(&self, listener: Arc<dyn EventListener>) {
        crate::sync::lock_recover(&self.listeners).push(listener);
    }
    pub fn query_request(
        &self,
        query: crate::queries::Query,
    ) -> Result<crate::queries::QueryResponse, AppError> {
        match query {
            crate::queries::Query::LoadWatches => crate::watch::load_definitions(&self.service)
                .map(|definitions| crate::queries::QueryResponse::Watches { definitions }),
            crate::queries::Query::OperationPlan { plan_id } => {
                crate::operations::stored_plan(&self.service, &plan_id).map(|plan| {
                    crate::queries::QueryResponse::OperationPlan {
                        record: plan.into(),
                    }
                })
            }
            crate::queries::Query::AgentHistory { task_id } => {
                crate::audit::agent_history(&self.service, &task_id)
                    .map(|history| crate::queries::QueryResponse::AgentHistory { history })
            }
            crate::queries::Query::OperationAudit => {
                crate::audit::CanonicalAudit::for_service(self.service.clone())
                    .list(500)
                    .map(|records| crate::queries::QueryResponse::OperationAudit {
                        records: records.into_iter().map(Into::into).collect(),
                    })
                    .map_err(AppError::storage)
            }
            crate::queries::Query::AgentTasks => crate::audit::agent_task_summaries(&self.service)
                .map(|tasks| crate::queries::QueryResponse::AgentTasks { tasks })
                .map_err(AppError::storage),
            crate::queries::Query::ModelStatus => crate::model::status(&self.service)
                .map(|status| crate::queries::QueryResponse::ModelStatus { status })
                .map_err(AppError::internal),
            crate::queries::Query::HostNetwork { request } => self
                .service
                .host_network()
                .read(&request)
                .map(|observation| crate::queries::QueryResponse::HostNetwork { observation })
                .map_err(|error| {
                    use mikomai_core::host_network::HostNetworkError as E;
                    let code = match error {
                        E::InvalidInput(_) => crate::error::ErrorCode::InvalidInput,
                        E::Unavailable(_) | E::Unsupported => crate::error::ErrorCode::Internal,
                    };
                    AppError::new(code, false, error.to_string())
                }),
            crate::queries::Query::LoadSettings => {
                let value = self
                    .service
                    .load_document("settings")
                    .map_err(AppError::storage)?;
                let settings: Option<crate::settings::SettingsRecord> = value
                    .map(serde_json::from_value)
                    .transpose()
                    .map_err(|e| AppError::storage(format!("invalid settings: {e}")))?;
                if let Some(ref s) = settings {
                    s.sync_runtime_flags(self.service.secrets().as_ref());
                } else {
                    self.service.secrets().set_keyring_disabled(false);
                }
                Ok(crate::queries::QueryResponse::Settings { settings })
            }
            crate::queries::Query::LoadSessions => {
                let value = self
                    .service
                    .load_document("sessions")
                    .map_err(AppError::storage)?;
                let state = value
                    .map(serde_json::from_value)
                    .transpose()
                    .map_err(|e| AppError::storage(format!("invalid sessions: {e}")))?;
                Ok(crate::queries::QueryResponse::Sessions { state })
            }
            crate::queries::Query::LoadConnections => {
                let value = self
                    .service
                    .load_document("connections")
                    .map_err(AppError::storage)?
                    .unwrap_or(json!([]));
                let connections = serde_json::from_value(value)
                    .map_err(|e| AppError::storage(format!("invalid connection records: {e}")))?;
                Ok(crate::queries::QueryResponse::Connections { connections })
            }
            crate::queries::Query::Task { task_id } => Ok(crate::queries::QueryResponse::Task {
                snapshot: self.query(&task_id)?,
            }),
            crate::queries::Query::FactIntentGraph {
                include_invalid,
                limit,
            } => {
                let effective_limit = if limit == 0 {
                    200
                } else {
                    (limit as usize).min(500)
                };
                let mut graph = match self.service.graph()?.fact_intent() {
                    Some(port) => port
                        .load_fact_intent_graph(include_invalid, effective_limit)
                        .map_err(|e| AppError::storage(e.message))?,
                    None => mikomai_core::domain::fact_intent::FactIntentGraphSnapshot::default(),
                };
                // Merge non-persistent in-memory active & recent runs so the DB graph
                // shows both currently executing and recently finished runs.
                let cached = self.service.cached_recent_runs(effective_limit);
                if !cached.is_empty() {
                    let mut by_id: std::collections::HashMap<
                        String,
                        mikomai_core::domain::fact_intent::RunRecord,
                    > = graph
                        .runs
                        .into_iter()
                        .map(|r| (r.run_id.clone(), r))
                        .collect();
                    for run in cached {
                        by_id.insert(run.run_id.clone(), run);
                    }
                    let mut merged: Vec<_> = by_id.into_values().collect();
                    merged.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
                    merged.truncate(effective_limit);
                    graph.runs = merged;
                }
                let cached_intents = self.service.cached_recent_intents(effective_limit);
                if !cached_intents.is_empty() {
                    let mut by_id: std::collections::HashMap<
                        String,
                        mikomai_core::domain::fact_intent::IntentRecord,
                    > = graph
                        .intents
                        .into_iter()
                        .map(|i| (i.intent_id.clone(), i))
                        .collect();
                    for intent in cached_intents {
                        by_id.insert(intent.intent_id.clone(), intent);
                    }
                    let mut merged: Vec<_> = by_id.into_values().collect();
                    merged.sort_by(|a, b| b.created_at.cmp(&a.created_at));
                    merged.truncate(effective_limit);
                    graph.intents = merged;
                }
                Ok(crate::queries::QueryResponse::FactIntentGraph { graph })
            }
            crate::queries::Query::FactHistory {
                fact_type,
                subject_id,
                dedup_key,
                limit,
            } => {
                let effective_limit = if limit == 0 {
                    20
                } else {
                    (limit as usize).min(200)
                };
                let entries = match self.service.graph()?.fact_intent() {
                    Some(port) => port
                        .get_fact_history(&fact_type, &subject_id, &dedup_key, effective_limit)
                        .map_err(|e| AppError::storage(e.message))?,
                    None => Vec::new(),
                };
                Ok(crate::queries::QueryResponse::FactHistory { entries })
            }
            crate::queries::Query::SnapshotHistory {
                device_id,
                source_kind,
                raw_command,
                limit,
            } => {
                let effective_limit = if limit == 0 {
                    20
                } else {
                    (limit as usize).min(200)
                };
                let entries = match self.service.graph()?.fact_intent() {
                    Some(port) => port
                        .get_snapshot_history(
                            device_id.as_deref(),
                            &source_kind,
                            raw_command.as_deref(),
                            effective_limit,
                        )
                        .map_err(|e| AppError::storage(e.message))?,
                    None => Vec::new(),
                };
                Ok(crate::queries::QueryResponse::SnapshotHistory { entries })
            }
            query => crate::queries::evaluate(query),
        }
    }
    pub fn query(&self, id: &str) -> Result<Snapshot, AppError> {
        if let Some(task) = self
            .tasks
            .lock()
            .map_err(|_| AppError::internal("task state unavailable"))?
            .get(id)
        {
            return Ok(task.snapshot.clone());
        }
        let document = self
            .service
            .load_document("tasks")
            .map_err(AppError::storage)?
            .ok_or_else(|| AppError::not_found("task not found"))?;
        let value = document
            .get("scheduled")
            .and_then(|tasks| tasks.get(id))
            .ok_or_else(|| AppError::not_found("task not found"))?;
        let snapshot: Snapshot = serde_json::from_value(value.clone())
            .map_err(|e| AppError::storage(format!("invalid task snapshot: {e}")))?;
        if snapshot
            .events
            .iter()
            .any(|e| !e.payload.validates_kind(e.kind))
        {
            return Err(AppError::storage("event kind/body mismatch"));
        }
        Ok(snapshot)
    }
    fn compact_snapshot_for_persistence(snapshot: &Snapshot) -> Snapshot {
        let stream_count = snapshot
            .events
            .iter()
            .filter(|e| e.kind == TaskEventKind::Stream)
            .count();
        if stream_count <= 4 {
            return snapshot.clone();
        }
        let mut compacted = snapshot.clone();
        let mut merged: Vec<TaskEvent> = Vec::with_capacity(compacted.events.len().min(64));
        for event in compacted.events {
            if let (
                Some(last),
                TaskEvent {
                    kind: TaskEventKind::Stream,
                    seq,
                    payload: TaskEventPayload::Stream { text, done },
                    ..
                },
            ) = (merged.last_mut(), &event)
            {
                if let TaskEventPayload::Stream {
                    text: prev_text,
                    done: prev_done,
                } = &mut last.payload
                {
                    prev_text.push_str(text);
                    *prev_done = *done;
                    last.seq = *seq;
                    continue;
                }
            }
            merged.push(event);
        }
        compacted.events = merged;
        compacted
    }

    pub(super) fn event_payload(
        &self,
        id: &str,
        kind: TaskEventKind,
        payload: TaskEventPayload,
    ) -> AppResult<()> {
        if !payload.validates_kind(kind) {
            return Err(AppError::internal("event kind/body mismatch"));
        }
        let is_transient = matches!(kind, TaskEventKind::Stream | TaskEventKind::Debug);
        let (event, persist_snapshot) = {
            let mut tasks = self
                .tasks
                .lock()
                .map_err(|_| AppError::internal("task state unavailable"))?;
            let task = tasks
                .get_mut(id)
                .ok_or_else(|| AppError::invalid_input("task not found"))?;
            let snapshot = &mut task.snapshot;
            snapshot.seq += 1;
            if let TaskEventPayload::Response { status, text } = &payload {
                snapshot.state = if *status == 0 {
                    TaskState::Completed
                } else {
                    TaskState::Failed
                };
                snapshot.result = text.clone();
            }
            if let Some(state) = TaskState::from_event(kind) {
                snapshot.state = state;
            }
            match &payload {
                TaskEventPayload::Lifecycle { text }
                    if matches!(
                        kind,
                        TaskEventKind::Completed
                            | TaskEventKind::Failed
                            | TaskEventKind::Cancelled
                            | TaskEventKind::Unknown
                            | TaskEventKind::AwaitingUser
                            | TaskEventKind::AwaitingApproval
                    ) =>
                {
                    snapshot.result = text.clone()
                }
                TaskEventPayload::Choice { prompt } if kind == TaskEventKind::AwaitingUser => {
                    snapshot.result = prompt.text.clone()
                }
                TaskEventPayload::Approval { request }
                    if kind == TaskEventKind::AwaitingApproval =>
                {
                    snapshot.result = request.message.clone()
                }
                TaskEventPayload::LockWait { wait } => snapshot.result = wait.message.clone(),
                _ => {}
            }
            let event = TaskEvent {
                task_id: id.into(),
                seq: snapshot.seq,
                version: 2,
                kind,
                payload,
            };
            snapshot.events.push(event.clone());
            // Stream and Debug deltas happen hundreds of times per turn; keeping them in memory
            // and persisting on lifecycle/terminal transitions avoids O(N^2) SQLite writes.
            let persist_snapshot = if is_transient {
                None
            } else {
                Some(Self::compact_snapshot_for_persistence(snapshot))
            };
            (event, persist_snapshot)
        };
        if let Some(snapshot) = persist_snapshot {
            let serialized =
                serde_json::to_value(&snapshot).map_err(|e| AppError::internal(e.to_string()))?;
            let snapshot_seq = snapshot.seq;
            self.service.update_internal("tasks", |value| {
                if value.get("scheduled").is_none() {
                    value["scheduled"] = json!({});
                }
                let existing_seq = value["scheduled"][id]["seq"].as_u64().unwrap_or(0);
                if existing_seq > snapshot_seq {
                    return Ok(());
                }
                value["scheduled"][id] = serialized.clone();
                Ok(())
            })?;
        }
        // Release all storage/state locks before callbacks; listeners may query/reenter.
        let listeners = self
            .listeners
            .lock()
            .map_err(|_| AppError::internal("listeners unavailable"))?
            .clone();
        for listener in listeners {
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                listener.on_event(event.clone())
            }));
        }
        Ok(())
    }
    pub fn submit(self: &Arc<Self>, command: Command) -> Result<String, AppError> {
        if let Command::RunWatch { watch_id } = &command {
            uuid::Uuid::parse_str(watch_id)
                .map_err(|_| AppError::invalid_input("invalid watch id"))?;
        }
        if let Command::MutateWatch { mutation } = &command {
            mutation.validate()?;
        }
        if let Command::UpdateCredentials { update } = &command {
            update.validate()?;
        }
        if let Command::UpdateSnmpCredentials { update } = &command {
            update.validate()?;
        }
        if let Command::CreateOperationPlan {
            connection_id,
            proposal,
            rationale,
        } = &command
        {
            uuid::Uuid::parse_str(connection_id)
                .map_err(|_| AppError::invalid_input("invalid connection id"))?;
            crate::operations::config_commands(proposal).map_err(AppError::invalid_input)?;
            if rationale.trim().is_empty() {
                return Err(AppError::invalid_input("operation rationale is required"));
            }
        }
        if let Command::ApproveOperation { plan_id, plan_hash }
        | Command::RejectOperation { plan_id, plan_hash } = &command
        {
            crate::operations::validate_plan_id(plan_id)?;
            if plan_hash.len() != 64 || !plan_hash.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(AppError::invalid_input("invalid operation plan hash"));
            }
        }
        if let Command::DeleteAgentTask { task_id }
        | Command::RerunAgentTaskDeterministic { task_id } = &command
        {
            uuid::Uuid::parse_str(task_id)
                .map_err(|_| AppError::invalid_input("invalid agent task id"))?;
        }
        if let Command::RegisterTaskFromAgentHistory {
            task_id,
            schedule_text,
        } = &command
        {
            uuid::Uuid::parse_str(task_id)
                .map_err(|_| AppError::invalid_input("invalid agent task id"))?;
            if schedule_text.trim().is_empty() {
                return Err(AppError::invalid_input(
                    mikomai_core::watch::SCHEDULE_PARSE_ERROR,
                ));
            }
        }
        if let Command::ConfigureModel { configuration } = &command {
            configuration.validate()?;
        }
        if let Command::SaveSettings { settings } = &command {
            settings.validate()?;
        }
        if let Command::SaveSessions { state } = &command {
            state.validate()?;
        }
        if let Command::SaveConnections { connections } = &command {
            crate::connections::validate_save(connections)?;
        }
        if let Command::TestConnection { request } = &command {
            request.validate()?;
        }
        if let Command::Chat { request } = &command {
            request.validate()?;
        }
        if let Command::ResumeTask {
            request, task_id, ..
        } = &command
        {
            request.validate()?;
            uuid::Uuid::parse_str(task_id.trim())
                .map_err(|e| AppError::invalid_input(format!("invalid agent task id: {e}")))?;
        }
        let runtime = self.service.runtime().map_err(AppError::internal)?;
        let id = uuid::Uuid::new_v4().to_string();
        let (sender, receiver) = watch::channel(false);
        let (resume, _) = watch::channel(0);
        self.tasks
            .lock()
            .map_err(|_| AppError::internal("task state unavailable"))?
            .insert(
                id.clone(),
                Task {
                    snapshot: Snapshot {
                        task_id: id.clone(),
                        state: TaskState::Queued,
                        seq: 0,
                        result: String::new(),
                        events: Vec::new(),
                    },
                    cancel: sender,
                    resume,
                },
            );
        // Reserve before callbacks: a queued listener may submit another control.
        let model_reservation = matches!(&command, Command::ConfigureModel { .. })
            .then(|| self.service.reserve_model_configuration());
        let watch_reservation = matches!(
            &command,
            Command::StartWatch | Command::StopWatch | Command::MutateWatch { .. }
        )
        .then(|| self.service.reserve_watch_control());
        if let Err(error) = self.event_payload(
            &id,
            TaskEventKind::Queued,
            TaskEventPayload::Lifecycle {
                text: String::new(),
            },
        ) {
            crate::sync::lock_recover(&self.tasks).remove(&id);
            return Err(AppError::storage(error));
        }
        let engine = self.clone();
        let task_id = id.clone();
        let context = TaskContext {
            id: task_id.clone(),
            cancel: receiver.clone(),
            engine: engine.clone(),
            slot: None,
            _cancel_owner: None,
        };
        runtime.spawn(async move {
            let result = context
                .scope(async {
                    let mut model_cancel = receiver.clone();
                    let _model_permit = if let Some(reservation) = model_reservation {
                        Some(tokio::select! {
                            permit = reservation => permit.map_err(|_| AppError::internal("model configuration queue closed"))?,
                            _ = model_cancel.changed() => return Err(AppError::cancelled("cancelled")),
                        })
                    } else { None };
                    let mut watch_cancel = receiver.clone();
                    let _watch_permit = if let Some(reservation) = watch_reservation {
                        Some(tokio::select! {
                            permit = reservation => permit.map_err(|_| AppError::internal("watch control queue closed"))?,
                            _ = watch_cancel.changed() => return Err(AppError::cancelled("cancelled")),
                        })
                    } else { None };
                    engine.run(&task_id, command, receiver.clone()).await
                })
                .await;
            let (state, text) = match result {
                Ok((state, text)) => (state, text),
                Err(error) => {
                    use crate::error::ErrorCode;
                    match error.code {
                        ErrorCode::Unknown => (TaskEventKind::Unknown, error.user_message),
                        ErrorCode::Cancelled => (TaskEventKind::Cancelled, String::new()),
                        _ if *receiver.borrow() => (TaskEventKind::Cancelled, String::new()),
                        _ => (TaskEventKind::Failed, error.user_message),
                    }
                }
            };
            if let Err(error) =
                engine.event_payload(&task_id, state, TaskEventPayload::Lifecycle { text })
            {
                if let Some(task) = crate::sync::lock_recover(&engine.tasks).get_mut(&task_id) {
                    task.snapshot.state = TaskState::Failed;
                    task.snapshot.result = format!("task result could not be saved: {error}");
                }
            }
        });
        Ok(id)
    }
    pub fn resume(&self, id: &str) -> Result<(), AppError> {
        let tasks = self
            .tasks
            .lock()
            .map_err(|_| AppError::internal("task state unavailable"))?;
        let task = tasks
            .get(id)
            .ok_or_else(|| AppError::not_found("task not found"))?;
        if task.snapshot.state != TaskState::AwaitingUser {
            return Err(AppError::invalid_state(
                "task is not waiting for a lock decision",
            ));
        }
        task.resume.send_modify(|generation| *generation += 1);
        Ok(())
    }
    pub(crate) async fn wait_device(
        &self,
        id: &str,
        key: &str,
        write: bool,
        serial: bool,
        cancel: &mut watch::Receiver<bool>,
    ) -> AppResult<crate::scheduling::DeviceLease> {
        let mut resume = self
            .tasks
            .lock()
            .map_err(|_| AppError::internal("task state unavailable"))?
            .get(id)
            .ok_or_else(|| AppError::invalid_input("task not found"))?
            .resume
            .subscribe();
        let settings = self.service.load_document("settings")?.unwrap_or(json!({}));
        let timeout = settings[if write {
            "deviceWriteLockWaitSeconds"
        } else {
            "deviceReadLockWaitSeconds"
        }]
        .as_u64()
        .filter(|n| *n > 0 && *n <= 3600)
        .unwrap_or(if write { 300 } else { 60 });
        loop {
            self.event_payload(
                id,
                TaskEventKind::WaitingDevice,
                TaskEventPayload::Lifecycle {
                    text: String::new(),
                },
            )?;
            let lock_root = self
                .service
                .data_dir()
                .map_or_else(crate::runtime_support::portable_app_data_dir, |p| {
                    Ok(p.to_path_buf())
                })?
                .join("locks");
            let waiting = self
                .service
                .device_locks
                .get_or_init(Default::default)
                .acquire(key, write, serial, false, lock_root, cancel);
            match tokio::time::timeout(std::time::Duration::from_secs(timeout), waiting).await {
                Ok(result) => {
                    let lease = result?;
                    self.lock_audit(key, write, "lock_acquired", lease.waited.as_millis() as u64)?;
                    return Ok(lease);
                }
                Err(_) => {
                    self.lock_audit(key, write, "lock_wait_timeout", timeout * 1000)?;
                    self.event_payload(
                        id,
                        TaskEventKind::AwaitingUser,
                        TaskEventPayload::LockWait {
                            wait: crate::event_payload::DeviceLockWait {
                                device: key.into(),
                                wait_seconds: timeout,
                                message: "機器のロック待ちが続いています。待機を続けるか中止してください。".into(),
                            },
                        },
                    )?;
                    if *cancel.borrow() {
                        return Err(AppError::cancelled("cancelled"));
                    }
                    tokio::select! {_=resume.changed()=>{},_=cancel.changed()=>return Err(AppError::cancelled("cancelled"))}
                }
            }
        }
    }
    pub(super) fn lock_audit(
        &self,
        key: &str,
        write: bool,
        phase: &str,
        waited_ms: u64,
    ) -> AppResult<()> {
        let class = if write {
            mikomai_core::domain::OperationClass::Change
        } else {
            mikomai_core::domain::OperationClass::ReadOnly
        };
        crate::audit::CanonicalAudit::for_service(self.service.clone()).append(
            &mikomai_core::audit::record(
                "device_lock",
                Some(key.into()),
                class,
                phase,
                &json!({"waited_ms":waited_ms}),
            ),
        )
    }
    pub fn cancel(&self, id: &str) -> Result<(), AppError> {
        let tasks = self
            .tasks
            .lock()
            .map_err(|_| AppError::internal("task state unavailable"))?;
        let task = tasks
            .get(id)
            .ok_or_else(|| AppError::not_found("task not found"))?;
        if task.snapshot.state.is_terminal() {
            return Err(AppError::invalid_state("task has ended"));
        }
        task.cancel
            .send(true)
            .map_err(|_| AppError::invalid_state("task has ended"))
    }
}

pub(super) struct ChatSink {
    pub(super) engine: Arc<Engine>,
    pub(super) id: String,
}
impl crate::chat::ChatListener for ChatSink {
    fn stream(&self, text: &str, done: bool) {
        let payload = TaskEventPayload::Stream {
            text: text.to_owned(),
            done,
        };
        if self
            .engine
            .event_payload(&self.id, TaskEventKind::Stream, payload)
            .is_err()
        {
            let _ = self.engine.cancel(&self.id);
        }
    }

    fn emit_typed(&self, kind: TaskEventKind, payload: TaskEventPayload) -> bool {
        if self.engine.event_payload(&self.id, kind, payload).is_err() {
            let _ = self.engine.cancel(&self.id);
        }
        true
    }
}
