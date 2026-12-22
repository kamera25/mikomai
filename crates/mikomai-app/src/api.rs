//! Synchronous submission/query/cancellation with ordered recoverable events.
use crate::error::AppError;
pub use crate::event_kind::TaskEventKind;
pub use crate::event_payload::TaskEventPayload;
use crate::scheduling::TaskScheduler;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};
use tokio::sync::watch;
#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Command {
    StartWatch,
    StopWatch,
    RunWatch {
        watch_id: String,
    },
    MutateWatch {
        mutation: crate::watch::WatchMutation,
    },
    UpdateCredentials {
        update: crate::credentials::CredentialUpdate,
    },
    CreateOperationPlan {
        connection_id: String,
        proposal: String,
        rationale: String,
    },
    ApproveOperation {
        plan_id: String,
        plan_hash: String,
    },
    DeleteAgentTask {
        task_id: String,
    },
    DeleteAllAgentTasks,
    RerunAgentTaskDeterministic {
        task_id: String,
    },
    RegisterTaskFromAgentHistory {
        task_id: String,
        schedule_text: String,
    },
    ConfigureModel {
        configuration: crate::model::ModelConfiguration,
    },
    SaveSettings {
        settings: crate::settings::SettingsRecord,
    },
    SaveSessions {
        state: crate::sessions::SessionStateRecord,
    },
    SaveConnections {
        connections: Vec<crate::connections::ConnectionRecord>,
    },
    Chat {
        request: crate::chat_input::ChatRequest,
    },
    ReadDevice {
        target: String,
        commands: Vec<String>,
        timeout_seconds: u32,
    },
    TestConnection {
        request: crate::connections::ConnectionTestRequest,
    },
    ExecuteApproved {
        plan_id: String,
        plan_hash: String,
    },
    Contract {
        fixture_json: String,
    },
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct TaskEvent {
    pub task_id: String,
    pub seq: u64,
    #[serde(deserialize_with = "deserialize_event_version")]
    pub version: u32,
    pub kind: TaskEventKind,
    pub payload: TaskEventPayload,
}
fn deserialize_event_version<'de, D: serde::Deserializer<'de>>(
    decoder: D,
) -> Result<u32, D::Error> {
    let version = u32::deserialize(decoder)?;
    if version == 2 {
        Ok(version)
    } else {
        Err(serde::de::Error::custom(format!(
            "unsupported TaskEvent version: {version}"
        )))
    }
}

/// Stable task lifecycle shared by native clients and the durable journal.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum TaskState {
    Queued,
    Running,
    WaitingDevice,
    AwaitingUser,
    AwaitingApproval,
    Completed,
    Failed,
    Cancelled,
    Unknown,
}
impl TaskState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Running => "running",
            Self::WaitingDevice => "waiting_device",
            Self::AwaitingUser => "awaiting_user",
            Self::AwaitingApproval => "awaiting_approval",
            Self::Completed => "completed",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
            Self::Unknown => "unknown",
        }
    }
    pub fn from_event(kind: TaskEventKind) -> Option<Self> {
        Some(match kind {
            TaskEventKind::Queued => Self::Queued,
            TaskEventKind::Running => Self::Running,
            TaskEventKind::WaitingDevice => Self::WaitingDevice,
            TaskEventKind::AwaitingUser => Self::AwaitingUser,
            TaskEventKind::AwaitingApproval => Self::AwaitingApproval,
            TaskEventKind::Completed => Self::Completed,
            TaskEventKind::Failed => Self::Failed,
            TaskEventKind::Cancelled => Self::Cancelled,
            TaskEventKind::Unknown => Self::Unknown,
            _ => return None,
        })
    }
    pub fn is_terminal(self) -> bool {
        matches!(
            self,
            Self::Completed | Self::Failed | Self::Cancelled | Self::Unknown
        )
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Snapshot {
    pub task_id: String,
    pub state: TaskState,
    pub seq: u64,
    pub result: String,
    pub events: Vec<TaskEvent>,
}
pub trait EventListener: Send + Sync {
    fn on_event(&self, event: TaskEvent);
}
struct Task {
    snapshot: Snapshot,
    cancel: watch::Sender<bool>,
    resume: watch::Sender<u64>,
}
pub struct Engine {
    pub(crate) service: Arc<crate::MikomaiService>,
    tasks: Mutex<HashMap<String, Task>>,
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
        payload: String,
    ) -> Result<TaskEvent, String> {
        if !self
            .tasks
            .lock()
            .map_err(|_| "task state unavailable")?
            .contains_key(id)
        {
            let (cancel, _) = watch::channel(false);
            let (resume, _) = watch::channel(0);
            self.tasks
                .lock()
                .map_err(|_| "task state unavailable")?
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
        self.event(id, kind, payload)?;
        Ok(self
            .query(id)?
            .events
            .last()
            .ok_or("missing event")?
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
                let settings = value
                    .map(serde_json::from_value)
                    .transpose()
                    .map_err(|e| AppError::storage(format!("invalid settings: {e}")))?;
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
    fn event(&self, id: &str, kind: TaskEventKind, payload: String) -> Result<(), String> {
        let payload = TaskEventPayload::from_legacy(kind, payload)?;
        self.event_payload(id, kind, payload)
    }
    fn event_payload(
        &self,
        id: &str,
        kind: TaskEventKind,
        payload: TaskEventPayload,
    ) -> Result<(), String> {
        if !payload.validates_kind(kind) {
            return Err("event kind/body mismatch".into());
        }
        let event = {
            let mut tasks = self.tasks.lock().map_err(|_| "task state unavailable")?;
            let task = tasks.get_mut(id).ok_or("task not found")?;
            let mut snapshot = task.snapshot.clone();
            snapshot.seq += 1;
            if !payload.validates_kind(kind) {
                return Err("event kind/body mismatch".into());
            }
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
            self.service.update_internal("tasks", |value| {
                if value.get("scheduled").is_none() {
                    value["scheduled"] = json!({});
                }
                value["scheduled"][id] =
                    serde_json::to_value(&snapshot).map_err(|e| e.to_string())?;
                Ok(())
            })?;
            task.snapshot = snapshot;
            event
        };
        // Release all storage/state locks before callbacks; listeners may query/reenter.
        let listeners = self
            .listeners
            .lock()
            .map_err(|_| "listeners unavailable")?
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
        if let Command::ApproveOperation { plan_id, plan_hash } = &command {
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
        ).then(|| self.service.reserve_watch_control());
        if let Err(error) = self.event(&id, TaskEventKind::Queued, String::new()) {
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
            if let Err(error) = engine.event(&task_id, state, text) {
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
    ) -> Result<crate::scheduling::DeviceLease, String> {
        let mut resume = self
            .tasks
            .lock()
            .map_err(|_| "task state unavailable")?
            .get(id)
            .ok_or("task not found")?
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
            self.event(id, TaskEventKind::WaitingDevice, String::new())?;
            let waiting = self
                .service
                .device_locks
                .get_or_init(Default::default)
                .acquire(
                    key,
                    write,
                    serial,
                    false,
                    crate::runtime_support::portable_app_data_dir()?.join("locks"),
                    cancel,
                );
            match tokio::time::timeout(std::time::Duration::from_secs(timeout), waiting).await {
                Ok(result) => {
                    let lease = result?;
                    self.lock_audit(key, "lock_acquired", lease.waited.as_millis() as u64)?;
                    return Ok(lease);
                }
                Err(_) => {
                    self.lock_audit(key, "lock_wait_timeout", timeout * 1000)?;
                    self.event(id,TaskEventKind::AwaitingUser,json!({"reason":"device_lock_timeout","device":key,"wait_seconds":timeout,"message":"機器のロック待ちが続いています。待機を続けるか中止してください。"}).to_string())?;
                    if *cancel.borrow() {
                        return Err("cancelled".into());
                    }
                    tokio::select! {_=resume.changed()=>{},_=cancel.changed()=>return Err("cancelled".into())}
                }
            }
        }
    }
    fn lock_audit(&self, key: &str, phase: &str, waited_ms: u64) -> Result<(), String> {
        crate::audit::CanonicalAudit::for_service(self.service.clone()).append(
            &mikomai_core::audit::record(
                "device_lock",
                Some(key.into()),
                mikomai_core::domain::OperationClass::ReadOnly,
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
    async fn run(
        self: &Arc<Self>,
        id: &str,
        command: Command,
        mut cancel: watch::Receiver<bool>,
    ) -> Result<(TaskEventKind, String), AppError> {
        let mut permit = Some(
            self.scheduler
                .acquire(&mut cancel)
                .await
                .map_err(AppError::from_legacy_message)?,
        );
        self.event(id, TaskEventKind::Running, String::new())
            .map_err(AppError::storage)?;
        match command {
            Command::DeleteAgentTask { task_id } => {
                crate::audit::delete_agent_audit_for(
                    &self.service,
                    uuid::Uuid::parse_str(&task_id)
                        .map_err(|e| AppError::invalid_input(e.to_string()))?,
                )
                .map_err(AppError::storage)?;
                Ok((TaskEventKind::Completed, String::new()))
            }
            Command::DeleteAllAgentTasks => {
                crate::audit::delete_all_agent_audits_for(&self.service)
                    .map_err(AppError::storage)?;
                Ok((TaskEventKind::Completed, String::new()))
            }
            Command::RerunAgentTaskDeterministic { task_id } => {
                let parsed = uuid::Uuid::parse_str(&task_id)
                    .map_err(|e| AppError::invalid_input(e.to_string()))?;
                let report = crate::watch::rerun_agent_task_deterministic(
                    &self.service,
                    parsed,
                    &cancel,
                )
                .await
                .map_err(AppError::from_legacy_message)?;
                self.event_payload(
                    id,
                    TaskEventKind::Stream,
                    TaskEventPayload::Stream {
                        text: report.clone(),
                        done: false,
                    },
                )
                .map_err(AppError::storage)?;
                self.event_payload(
                    id,
                    TaskEventKind::Stream,
                    TaskEventPayload::Stream {
                        text: String::new(),
                        done: true,
                    },
                )
                .map_err(AppError::storage)?;
                Ok((TaskEventKind::Completed, report))
            }
            Command::RegisterTaskFromAgentHistory {
                task_id,
                schedule_text,
            } => {
                let parsed = uuid::Uuid::parse_str(&task_id)
                    .map_err(|e| AppError::invalid_input(e.to_string()))?;
                let service = self.service.clone();
                let context = TaskContext::current()
                    .ok_or_else(|| AppError::internal("task context missing"))?;
                let change = tokio::task::spawn_blocking(move || {
                    context.scope_sync(|| {
                        crate::watch::register_task_from_history(&service, parsed, &schedule_text)
                    })
                })
                .await
                .map_err(|_| AppError::internal("register task worker failed"))?
                .map_err(AppError::from_legacy_message)?;
                self.event_payload(
                    id,
                    TaskEventKind::WatchChanged,
                    TaskEventPayload::WatchChange { change },
                )
                .map_err(AppError::storage)?;
                Ok((TaskEventKind::Completed, String::new()))
            }
            Command::ConfigureModel { configuration } => {
                let context = TaskContext::current()
                    .ok_or_else(|| AppError::internal("task context missing"))?;
                let service = self.service.clone();
                tokio::task::spawn_blocking(move || {
                    context.scope_sync(|| crate::model::configure(&service, configuration))
                })
                .await
                .map_err(|_| AppError::internal("model configuration worker failed"))?
                .map_err(AppError::from_legacy_message)?;
                if *cancel.borrow() {
                    return Err(AppError::cancelled("cancelled"));
                }
                Ok((TaskEventKind::Completed, String::new()))
            }
            Command::SaveSettings { settings } => {
                self.service
                    .save_document(
                        "settings",
                        &serde_json::to_value(settings)
                            .map_err(|e| AppError::internal(e.to_string()))?,
                    )
                    .map_err(AppError::storage)?;
                Ok((TaskEventKind::Completed, String::new()))
            }
            Command::SaveSessions { state } => {
                self.service
                    .save_document(
                        "sessions",
                        &serde_json::to_value(state)
                            .map_err(|e| AppError::internal(e.to_string()))?,
                    )
                    .map_err(AppError::storage)?;
                Ok((TaskEventKind::Completed, String::new()))
            }
            Command::SaveConnections { connections } => {
                self.service
                    .save_document(
                        "connections",
                        &serde_json::to_value(connections)
                            .map_err(|e| AppError::internal(e.to_string()))?,
                    )
                    .map_err(AppError::storage)?;
                Ok((TaskEventKind::Completed, String::new()))
            }
            Command::Contract { fixture_json } => {
                let fixture: Value = serde_json::from_str(&fixture_json)
                    .map_err(|e| AppError::invalid_input(e.to_string()))?;
                for state in fixture["states"]
                    .as_array()
                    .ok_or_else(|| AppError::invalid_input("contract states missing"))?
                {
                    let state = state
                        .as_str()
                        .ok_or_else(|| AppError::invalid_input("invalid contract state"))?;
                    if matches!(
                        state,
                        "awaiting_user" | "awaiting_approval" | "waiting_device"
                    ) {
                        permit.take();
                        self.event(
                            id,
                            TaskEventKind::from_wire(state).map_err(AppError::invalid_input)?,
                            String::new(),
                        )
                        .map_err(AppError::storage)?;
                    } else if state == "running" {
                        if permit.is_none() {
                            permit = Some(
                                self.scheduler
                                    .acquire(&mut cancel)
                                    .await
                                    .map_err(AppError::from_legacy_message)?,
                            );
                        }
                        self.event(
                            id,
                            TaskEventKind::from_wire(state).map_err(AppError::invalid_input)?,
                            String::new(),
                        )
                        .map_err(AppError::storage)?;
                    } else {
                        return Err(AppError::invalid_input("invalid contract transition"));
                    }
                }
                if let Some(events) = fixture["events"].as_array() {
                    for value in events {
                        let kind: TaskEventKind = serde_json::from_value(value["kind"].clone())
                            .map_err(|e| AppError::invalid_input(e.to_string()))?;
                        let payload: TaskEventPayload =
                            serde_json::from_value(value["payload"].clone())
                                .map_err(|e| AppError::invalid_input(e.to_string()))?;
                        self.event_payload(id, kind, payload)
                            .map_err(AppError::storage)?;
                    }
                }
                Ok((
                    TaskEventKind::Completed,
                    fixture["result"].as_str().unwrap_or("").into(),
                ))
            }
            Command::ReadDevice {
                target,
                commands,
                timeout_seconds,
            } => {
                let connection = crate::native_execution::connection(&target)
                    .map_err(AppError::from_legacy_message)?;
                permit.take();
                self.event(id, TaskEventKind::WaitingDevice, String::new())
                    .map_err(AppError::storage)?;
                let result = crate::native_execution::read_task(
                    id,
                    &connection,
                    commands,
                    timeout_seconds,
                    &mut cancel,
                    &self.scheduler,
                )
                .await
                .map_err(AppError::from_legacy_message)?;
                if result.status == "completed" {
                    Ok((TaskEventKind::Completed, result.payload.to_string()))
                } else {
                    Ok((
                        TaskEventKind::from_wire(&result.status).map_err(AppError::internal)?,
                        result.payload.to_string(),
                    ))
                }
            }
            Command::TestConnection { request } => {
                permit.take();
                self.event(id, TaskEventKind::WaitingDevice, String::new())
                    .map_err(AppError::storage)?;
                let (succeeded, message) = crate::native_execution::test_connection_task(
                    id,
                    request,
                    &mut cancel,
                    &self.scheduler,
                )
                .await
                .map_err(AppError::from_legacy_message)?;
                if succeeded {
                    Ok((TaskEventKind::Completed, message))
                } else {
                    Ok((TaskEventKind::Failed, message))
                }
            }
            Command::StartWatch => {
                let context = TaskContext::current()
                    .ok_or_else(|| AppError::internal("task context missing"))?;
                tokio::task::spawn_blocking(move || context.scope_sync(crate::watch::start))
                    .await
                    .map_err(|_| AppError::internal("watch start worker failed"))?
                    .map_err(AppError::from_legacy_message)?;
                Ok((TaskEventKind::Completed, String::new()))
            }
            Command::StopWatch => {
                permit.take();
                crate::watch::stop(self)
                    .await
                    .map_err(AppError::from_legacy_message)?;
                Ok((TaskEventKind::Completed, String::new()))
            }
            Command::RunWatch { watch_id } => {
                permit.take();
                let (result, _watch_guard) = crate::watch::run(watch_id, &cancel)
                    .await
                    .map_err(AppError::from_legacy_message)?;
                let terminal = result.terminal_kind();
                let text = result.display_text();
                self.event_payload(
                    id,
                    TaskEventKind::WatchRun,
                    TaskEventPayload::WatchRun { result },
                )
                .map_err(AppError::storage)?;
                Ok((terminal, text))
            }
            Command::MutateWatch { mutation } => {
                let context = TaskContext::current()
                    .ok_or_else(|| AppError::internal("task context missing"))?;
                let change = tokio::task::spawn_blocking(move || {
                    context.scope_sync(|| mutation.apply())
                })
                .await
                .map_err(|_| AppError::internal("watch update worker failed"))?
                .map_err(AppError::from_legacy_message)?;
                self.event_payload(
                    id,
                    TaskEventKind::WatchChanged,
                    TaskEventPayload::WatchChange { change },
                )
                .map_err(AppError::storage)?;
                Ok((TaskEventKind::Completed, String::new()))
            }
            Command::UpdateCredentials { update } => {
                tokio::task::spawn_blocking(move || update.apply())
                    .await
                    .map_err(|_| AppError::internal("credential update worker failed"))?
                    .map_err(AppError::from_legacy_message)?;
                Ok((TaskEventKind::Completed, String::new()))
            }
            Command::CreateOperationPlan {
                connection_id,
                proposal,
                rationale,
            } => {
                let context = TaskContext::current()
                    .ok_or_else(|| AppError::internal("task context missing"))?;
                let plan = tokio::task::spawn_blocking(move || {
                    context.scope_sync(|| {
                        crate::operations::prepare_config_plan(
                            &connection_id,
                            &proposal,
                            &rationale,
                        )
                    })
                })
                .await
                .map_err(|_| AppError::internal("operation planning worker failed"))?
                .map_err(AppError::from_legacy_message)?;
                self.event_payload(
                    id,
                    TaskEventKind::OperationPlan,
                    TaskEventPayload::Approval {
                        request: crate::event_payload::ApprovalRequest {
                            id: plan.id.to_string(),
                            plan_hash: plan.plan_hash,
                            tool_id: plan.tool_id,
                            target: plan.target,
                            rationale: plan.rationale,
                            status: plan.status,
                            args: plan.args.into(),
                            message: String::new(),
                        },
                    },
                )
                .map_err(AppError::storage)?;
                Ok((TaskEventKind::Completed, String::new()))
            }
            Command::ApproveOperation { plan_id, plan_hash } => {
                let context = TaskContext::current()
                    .ok_or_else(|| AppError::internal("task context missing"))?;
                tokio::task::spawn_blocking(move || {
                    context.scope_sync(|| crate::operations::approve_plan(&plan_id, &plan_hash))
                })
                .await
                .map_err(|_| AppError::internal("operation approval worker failed"))?
                .map_err(AppError::from_legacy_message)?;
                Ok((TaskEventKind::Completed, String::new()))
            }
            Command::ExecuteApproved { plan_id, plan_hash } => {
                // Lock waiting never occupies a scheduler slot.
                permit.take();
                self.event(id, TaskEventKind::WaitingDevice, String::new())
                    .map_err(AppError::storage)?;
                let task_cancel = cancel.clone();
                let context = TaskContext::current()
                    .ok_or_else(|| AppError::internal("task context missing"))?;
                let result = tokio::task::spawn_blocking(move || {
                    context.scope_sync(|| {
                        crate::native_execution::execute_approved_with_cancel(
                            &plan_id,
                            &plan_hash,
                            task_cancel,
                        )
                    })
                })
                .await
                .map_err(|_| {
                    AppError::unknown("operation worker stopped before reporting its result")
                })?
                .map_err(AppError::from_legacy_message)?;
                let kind = result.terminal_kind();
                let text = result.display_text();
                self.event_payload(
                    id,
                    TaskEventKind::OperationExecution,
                    TaskEventPayload::OperationExecution { result },
                )
                .map_err(AppError::storage)?;
                Ok((kind, text))
            }
            Command::Chat { request } => {
                if let Some(proposal) = crate::watch::maybe_propose_from_chat(
                    &self.service,
                    &request.message,
                    &request.devices,
                ) {
                    let summary = proposal.summary.clone();
                    self.event_payload(
                        id,
                        TaskEventKind::TaskProposal,
                        TaskEventPayload::TaskProposal { proposal },
                    )
                    .map_err(AppError::storage)?;
                    return Ok((TaskEventKind::AwaitingApproval, summary));
                }
                let agent = request.agent;
                permit.take();
                permit = Some(
                    self.scheduler
                        .acquire(&mut cancel)
                        .await
                        .map_err(AppError::from_legacy_message)?,
                );
                let sink: Arc<dyn crate::chat::ChatListener> = Arc::new(ChatSink {
                    engine: self.clone(),
                    id: id.into(),
                });
                let slot = Arc::new(Mutex::new(permit.take()));
                let mut context = TaskContext::current()
                    .ok_or_else(|| AppError::internal("task context missing"))?;
                context.slot = Some(slot.clone());
                let mut job = tokio::task::spawn_blocking(move || {
                    context.scope_sync(|| {
                        if agent {
                            crate::agent_chat::invoke_agent(&request, Some(sink))
                        } else {
                            crate::chat::assistant_chat(&request, Some(sink))
                        }
                    })
                });
                let response = tokio::select! {
                    response = &mut job => response
                        .map_err(|_| AppError::internal("chat worker failed"))?
                        .map_err(AppError::from_legacy_message)?,
                    _ = cancel.changed() => {
                        let _ = job.await;
                        return Err(AppError::cancelled("cancelled"));
                    }
                };
                let state = if response.contains("__ASK_HUMAN__") {
                    TaskEventKind::AwaitingUser
                } else if response.contains("__MIKOMAI_APPROVAL_PLAN__")
                    || response.contains("承認")
                {
                    TaskEventKind::AwaitingApproval
                } else {
                    TaskEventKind::Completed
                };
                crate::sync::lock_recover(&slot).take();
                Ok((state, response))
            }
        }
    }
}
struct ChatSink {
    engine: Arc<Engine>,
    id: String,
}
impl crate::chat::ChatListener for ChatSink {
    fn stream(&self, text: &str, done: bool) {
        let kind = if text.starts_with("__MIKOMAI_DEBUG__") {
            TaskEventKind::Debug
        } else if text.starts_with("__MIKOMAI_APPROVAL_PLAN__") {
            TaskEventKind::OperationPlan
        } else {
            TaskEventKind::Stream
        };
        if self
            .engine
            .event(&self.id, kind, json!({"text":text,"done":done}).to_string())
            .is_err()
        {
            let _ = self.engine.cancel(&self.id);
        }
    }
}

/// Explicitly carried across asynchronous and blocking boundaries. Task-local
/// access exists only while the remaining legacy callbacks lack context args.
#[derive(Clone)]
pub(crate) struct TaskContext {
    pub(crate) id: String,
    pub(crate) cancel: watch::Receiver<bool>,
    pub(crate) engine: Arc<Engine>,
    slot: Option<Slot>,
    _cancel_owner: Option<Arc<watch::Sender<bool>>>,
}
tokio::task_local! { static TASK_CONTEXT: TaskContext; }
impl TaskContext {
    pub(crate) fn current() -> Option<Self> {
        TASK_CONTEXT.try_with(Clone::clone).ok()
    }
    pub(crate) async fn scope<F: std::future::Future>(self, future: F) -> F::Output {
        TASK_CONTEXT.scope(self, future).await
    }
    pub(crate) fn scope_sync<T>(self, job: impl FnOnce() -> T) -> T {
        TASK_CONTEXT.sync_scope(self, job)
    }
}
pub(crate) fn current_task_id() -> Option<String> {
    TaskContext::current()
        .map(|context| context.id)
        .filter(|id| !id.is_empty())
}
pub fn current_engine() -> Arc<Engine> {
    TaskContext::current()
        .expect("application calls require an owned service context")
        .engine
}
pub(crate) fn lock_audit(key: &str, phase: &str, waited_ms: u64) -> Result<(), String> {
    crate::audit::operation_audit_log()?.append(&mikomai_core::audit::record(
        "device_lock",
        Some(key.into()),
        mikomai_core::domain::OperationClass::ReadOnly,
        phase,
        &json!({"waited_ms":waited_ms}),
    ))
}

type Slot = Arc<Mutex<Option<tokio::sync::OwnedSemaphorePermit>>>;
pub(crate) fn release_task_slot() {
    if let Some(slot) = current_task_slot() {
        crate::sync::lock_recover(&slot).take();
    }
}
pub(crate) async fn reclaim_task_slot(
    slot: Option<Slot>,
    cancel: &mut watch::Receiver<bool>,
) -> Result<(), String> {
    if let Some(slot) = slot {
        let permit = current_engine().scheduler.acquire(cancel).await?;
        *crate::sync::lock_recover(&slot) = Some(permit);
    }
    Ok(())
}
pub(crate) fn current_task_slot() -> Option<Slot> {
    TaskContext::current().and_then(|context| context.slot)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn engines_isolate_journals_listeners_and_legacy_model_state() {
        struct Listener(Mutex<Vec<TaskEvent>>);
        impl EventListener for Listener {
            fn on_event(&self, event: TaskEvent) {
                self.0.lock().unwrap().push(event);
            }
        }
        let root =
            std::env::temp_dir().join(format!("mikomai-engine-isolation-{}", uuid::Uuid::new_v4()));
        let first = Arc::new(Engine::new(Arc::new(crate::MikomaiService::at(
            root.join("first"),
        ))));
        let second = Arc::new(Engine::new(Arc::new(crate::MikomaiService::at(
            root.join("second"),
        ))));
        let listener = Arc::new(Listener(Mutex::new(vec![])));
        first.subscribe(listener.clone());
        first
            .trace_event(
                "one",
                TaskEventKind::CoreResponse,
                json!({"status":0,"text":"first"}).to_string(),
            )
            .unwrap();
        second
            .trace_event(
                "two",
                TaskEventKind::CoreResponse,
                json!({"status":0,"text":"second"}).to_string(),
            )
            .unwrap();
        let recovered = Engine::new(first.service.clone());
        let persisted = recovered.query("one").unwrap();
        assert_eq!(persisted.result, "first");
        assert_eq!(persisted.events[0].kind, TaskEventKind::CoreResponse);
        let mut document = first.service.load_document("tasks").unwrap().unwrap();
        document["scheduled"]["one"]["events"][0]["kind"] = json!("future_event");
        first.service.save_internal("tasks", &document).unwrap();
        assert_eq!(
            recovered.query("one").unwrap_err().code,
            crate::error::ErrorCode::Storage
        );
        document["scheduled"]["one"]["events"][0]["kind"] = json!("core_response");
        document["scheduled"]["one"]["events"][0]["version"] = json!(3);
        first.service.save_internal("tasks", &document).unwrap();
        assert_eq!(
            recovered.query("one").unwrap_err().code,
            crate::error::ErrorCode::Storage
        );
        document["scheduled"]["one"]["events"][0]["version"] = json!(1);
        first.service.save_internal("tasks", &document).unwrap();
        assert_eq!(
            recovered.query("one").unwrap_err().code,
            crate::error::ErrorCode::Storage
        );
        document["scheduled"]["one"]["events"][0]["version"] = json!(2);
        let original_body = document["scheduled"]["one"]["events"][0]["payload"].clone();
        document["scheduled"]["one"]["events"][0]["payload"] =
            serde_json::to_value(TaskEventPayload::Stream {
                text: "wrong body".into(),
                done: false,
            })
            .unwrap();
        first.service.save_internal("tasks", &document).unwrap();
        assert_eq!(
            recovered.query("one").unwrap_err().code,
            crate::error::ErrorCode::Storage
        );
        document["scheduled"]["one"]["events"][0]["payload"] = original_body;
        first.service.save_internal("tasks", &document).unwrap();
        assert_eq!(first.query("one").unwrap().result, "first");
        assert_eq!(
            second.query("one").unwrap_err().code,
            crate::error::ErrorCode::NotFound
        );
        assert_eq!(
            first.query("two").unwrap_err().code,
            crate::error::ErrorCode::NotFound
        );
        assert_eq!(listener.0.lock().unwrap().len(), 1);
        first.with_scope(|| {
            crate::shared_service()
                .llama
                .set_params(0.3, 1.1, 1024, 32)
                .unwrap();
            crate::llm_runtime::cancel();
            assert!(crate::shared_service()
                .llama
                .cancellation_flag()
                .load(std::sync::atomic::Ordering::Relaxed));
        });
        second.with_scope(|| {
            use mikomai_core::port::InferencePort;
            assert!(!crate::shared_service()
                .llama
                .cancellation_flag()
                .load(std::sync::atomic::Ordering::Relaxed));
            assert_eq!(
                crate::shared_service()
                    .llama
                    .capabilities()
                    .token_limits
                    .context_window,
                Some(8192)
            );
        });
    }
    #[tokio::test]
    async fn legacy_context_retains_cancellation_channel_for_spawned_jobs() {
        let engine = Arc::new(Engine::default());
        let job = engine.with_scope(|| {
            let context = TaskContext::current().unwrap();
            tokio::spawn(context.scope(async {
                let mut cancel = crate::scheduling::current_cancellation().unwrap();
                assert!(tokio::time::timeout(
                    std::time::Duration::from_millis(20),
                    cancel.changed()
                )
                .await
                .is_err());
                assert!(!*cancel.borrow());
            }))
        });
        job.await.unwrap();
    }
    #[tokio::test]
    async fn final_service_owner_can_drop_on_an_async_thread() {
        let owned = Arc::new(Engine::default());
        let weak = Arc::downgrade(&owned.service);
        owned.with_scope(|| {
            crate::shared_service().runtime().unwrap();
        });
        drop(owned);
        assert!(weak.upgrade().is_none());
    }
    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn context_survives_async_blocking_round_trips_without_cross_task_leaks() {
        let mut jobs = vec![];
        for n in 0..20 {
            let engine = Arc::new(Engine::default());
            let (sender, mut cancel) = watch::channel(false);
            let permit = engine.scheduler.acquire(&mut cancel).await.unwrap();
            let slot = Arc::new(Mutex::new(Some(permit)));
            let context = TaskContext {
                id: format!("task-{n}"),
                cancel: cancel.clone(),
                engine: engine.clone(),
                slot: Some(slot.clone()),
                _cancel_owner: None,
            };
            jobs.push(tokio::spawn(context.clone().scope(async move {
                for _ in 0..10 {
                    tokio::task::yield_now().await;
                    assert_eq!(
                        current_task_id().as_deref(),
                        Some(format!("task-{n}").as_str())
                    );
                }
                if n % 2 == 0 {
                    sender.send(true).unwrap();
                }
                let id = context.id.clone();
                tokio::task::spawn_blocking(move || {
                    assert!(TaskContext::current().is_none());
                    context.scope_sync(|| {
                        crate::shared_service()
                            .run(async {
                                tokio::task::yield_now().await;
                                assert_eq!(current_task_id().as_deref(), Some(id.as_str()));
                                assert_eq!(
                                    *crate::scheduling::current_cancellation().unwrap().borrow(),
                                    n % 2 == 0
                                );
                                assert!(Arc::ptr_eq(&current_engine(), &engine));
                                release_task_slot();
                                assert_eq!(engine.scheduler.0.available_permits(), 5);
                                if n % 2 != 0 {
                                    reclaim_task_slot(current_task_slot(), &mut cancel)
                                        .await
                                        .unwrap();
                                    assert_eq!(engine.scheduler.0.available_permits(), 4);
                                    release_task_slot();
                                }
                            })
                            .unwrap();
                    });
                    assert!(TaskContext::current().is_none());
                })
                .await
                .unwrap();
            })));
        }
        for job in jobs {
            job.await.unwrap();
        }
        assert!(TaskContext::current().is_none());
    }
    #[test]
    fn public_failures_expose_codes_without_classifying_messages() {
        let test_engine = crate::api::test_engine();
        test_engine.with_scope(|| {
            use crate::error::ErrorCode;
            let engine = Engine::default();
            let missing = engine.cancel("missing").unwrap_err();
            assert_eq!(missing.code, ErrorCode::NotFound);
            assert!(!missing.retryable);
            assert_eq!(
                engine.resume("missing").unwrap_err().code,
                ErrorCode::NotFound
            );
            let (cancel, _receiver) = watch::channel(false);
            let (resume, _) = watch::channel(0);
            engine.tasks.lock().unwrap().insert(
                "finished".into(),
                Task {
                    snapshot: Snapshot {
                        task_id: "finished".into(),
                        state: TaskState::Unknown,
                        seq: 0,
                        result: "sent but unconfirmed".into(),
                        events: vec![],
                    },
                    cancel,
                    resume,
                },
            );
            assert_eq!(
                engine.cancel("finished").unwrap_err().code,
                ErrorCode::InvalidState
            );
            assert_eq!(
                engine.resume("finished").unwrap_err().code,
                ErrorCode::InvalidState
            );
            let changed_message = AppError::not_found("タスクが見つかりません");
            assert_eq!(changed_message.code, missing.code);
            assert_eq!(
                serde_json::from_str::<AppError>(&serde_json::to_string(&changed_message).unwrap())
                    .unwrap(),
                changed_message
            );
        })
    }
    #[test]
    fn stored_event_rejects_unknown_kind_and_version() {
        let mut value = json!({"task_id":"test","seq":1,"version":2,"kind":"running","payload":{"type":"lifecycle","text":""}});
        assert!(serde_json::from_value::<TaskEvent>(value.clone()).is_ok());
        value["kind"] = json!("compeleted");
        assert!(serde_json::from_value::<TaskEvent>(value.clone()).is_err());
        value["kind"] = json!("running");
        value["version"] = json!(3);
        assert!(serde_json::from_value::<TaskEvent>(value).is_err());
    }
    #[test]
    fn journal_states_round_trip_and_reject_unknown_values() {
        let test_engine = crate::api::test_engine();
        test_engine.with_scope(|| {
            for state in [
                TaskState::Queued,
                TaskState::Running,
                TaskState::WaitingDevice,
                TaskState::AwaitingUser,
                TaskState::AwaitingApproval,
                TaskState::Completed,
                TaskState::Failed,
                TaskState::Cancelled,
                TaskState::Unknown,
            ] {
                let wire = serde_json::to_string(&state).unwrap();
                assert_eq!(wire, format!("\"{}\"", state.as_str()));
                assert_eq!(serde_json::from_str::<TaskState>(&wire).unwrap(), state);
                assert_eq!(
                    TaskState::from_event(TaskEventKind::from_wire(state.as_str()).unwrap()),
                    Some(state)
                );
            }
            assert!(serde_json::from_str::<TaskState>("\"compeleted\"").is_err());
            assert_eq!(TaskState::from_event(TaskEventKind::Stream), None);
            assert!(!TaskState::AwaitingApproval.is_terminal());
            assert!(TaskState::Unknown.is_terminal());
        })
    }
    #[tokio::test(flavor = "multi_thread")]
    async fn lock_timeout_releases_all_slots_and_requires_explicit_resume_or_cancel() {
        let test_engine = crate::api::test_engine();
        test_engine
            .with_async_scope(async {
                let _environment = crate::tests::TEST_ENV_LOCK.lock().unwrap();
                let service = crate::shared_service();
                let previous = service.load_document("settings").unwrap();
                service
                    .save_document("settings", &json!({"deviceReadLockWaitSeconds":1}))
                    .unwrap();
                let engine = Arc::new(Engine::new(service.clone()));
                let id = uuid::Uuid::new_v4().to_string();
                let (sender, mut cancel) = watch::channel(false);
                let (resume, _) = watch::channel(0);
                engine.tasks.lock().unwrap().insert(
                    id.clone(),
                    Task {
                        snapshot: Snapshot {
                            task_id: id.clone(),
                            state: TaskState::Queued,
                            seq: 0,
                            result: String::new(),
                            events: vec![],
                        },
                        cancel: sender,
                        resume,
                    },
                );
                let locks = service.device_locks.get_or_init(Default::default);
                let root = crate::runtime_support::portable_app_data_dir()
                    .unwrap()
                    .join("locks");
                let key = format!("device:{id}");
                let held = locks
                    .acquire(&key, true, false, false, root, &mut cancel)
                    .await
                    .unwrap();
                let task = {
                    let engine = engine.clone();
                    let id = id.clone();
                    let key = key.clone();
                    tokio::spawn(async move {
                        engine
                            .wait_device(&id, &key, false, false, &mut cancel)
                            .await
                    })
                };
                let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
                while engine.query(&id).unwrap().state != TaskState::AwaitingUser {
                    assert!(std::time::Instant::now() < deadline);
                    tokio::time::sleep(std::time::Duration::from_millis(10)).await;
                }
                assert_eq!(engine.scheduler.0.available_permits(), 5);
                drop(held);
                tokio::time::sleep(std::time::Duration::from_millis(20)).await;
                assert!(
                    !task.is_finished(),
                    "must not automatically resume after timeout"
                );
                engine.resume(&id).unwrap();
                assert!(task.await.unwrap().is_ok());
                let snapshot = engine.query(&id).unwrap();
                assert!(snapshot
                    .events
                    .iter()
                    .any(|e| e.kind == TaskEventKind::AwaitingUser));
                assert!(snapshot.events.windows(2).all(|e| e[1].seq == e[0].seq + 1));
                service
                    .save_document("settings", &previous.unwrap_or(json!({})))
                    .unwrap();
            })
            .await
    }
}

/// Each test owns its canonical database, including jobs still winding down.
#[cfg(test)]
pub(crate) fn test_engine() -> Arc<Engine> {
    Arc::new(Engine::new(Arc::new(crate::service::MikomaiService::at(
        std::env::temp_dir().join(format!("mikomai-test-engine-{}", uuid::Uuid::new_v4())),
    ))))
}
