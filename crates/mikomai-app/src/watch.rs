//! Service-owned watch scheduling and journaled native probes.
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
        .map_err(|_| "Watch runtime state is unavailable")?;
    state
        .as_ref()
        .filter(|s| s.runtime.active.load(Ordering::SeqCst))
        .map(|s| s.runtime.clone())
        .ok_or_else(|| "Watch scheduler has not been started".into())
}
fn active_watch_service(
) -> Result<Arc<mikomai_adapters::portable_watch::PortableWatchService>, String> {
    Ok(active_runtime()?.service.clone())
}
pub(crate) fn start() -> Result<(), String> {
    let owner = state();
    let mut state = owner
        .lock()
        .map_err(|_| "Watch runtime state is unavailable")?;
    if state.is_some() {
        return Ok(());
    }
    let engine = crate::api::current_engine();
    let service = shared_service();
    // Initialize the store, then acquire ownership before reading definitions.
    // A previous owner may still persist its final run during handover.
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
                    .ok_or("Watch service has been released")?
                    .save_internal(
                        "watches",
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
        .map_err(|_| "Watch runtime state is unavailable")?
        .take();
    if let Some(mut controller) = controller {
        controller.runtime.active.store(false, Ordering::SeqCst);
        controller.stop.send_replace(true);
        if let Some(driver) = controller.driver.take() {
            driver.await.map_err(|_| "Watch scheduler failed to stop")?;
        }
        let tasks: Vec<_> = controller
            .runtime
            .jobs
            .lock()
            .map_err(|_| "Watch jobs unavailable")?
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
                .map_err(|_| "Watch jobs unavailable")?
                .is_empty()
            {
                break;
            }
            idle.await;
        }
        // Wait for each run's terminal journal/callback as well as its probe.
        // The ownership lease stays held until notifications have finished.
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
        .map_err(|_| "Watch run terminal journal was not confirmed")?;
    }
    Ok(())
}
struct NativeProbe;
impl mikomai_adapters::portable_watch::WatchPrimitiveExecutor for NativeProbe {
    fn execute<'a>(
        &'a self,
        call: &'a domain::CallStep,
    ) -> mikomai_adapters::portable_watch::WatchFuture<'a, Result<serde_json::Value, String>> {
        let device = call.args.device.clone();
        Box::pin(async move {
            let context = TaskContext::current().ok_or("watch task context missing")?;
            let output = tokio::task::spawn_blocking(move || {
                context.scope_sync(|| {
                    crate::native_execution::execute_tool(
                        "get_state",
                        &serde_json::json!({"hostname":device}),
                        &serde_json::json!({"resource":"cpu", "watch_run":true}),
                    )
                })
            })
            .await
            .map_err(|_| "watch probe worker failed")??;
            serde_json::from_str(&output).map_err(|e| format!("invalid CPU probe output: {e}"))
        })
    }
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
        match self.outcome {
            WatchRunOutcome::Skipped => "監視を見送りました".into(),
            WatchRunOutcome::Cancelled => "監視を中止しました".into(),
            _ => "監視を実行しました".into(),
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
        .ok_or("watch task context missing")?
        .id;
    runtime
        .jobs
        .lock()
        .map_err(|_| "Watch jobs unavailable")?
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
    } else if record.is_none() {
        WatchRunOutcome::Skipped
    } else if record.as_ref().is_some_and(|r| r.error.is_some()) {
        WatchRunOutcome::Failed
    } else {
        WatchRunOutcome::Completed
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
            Self::SetEnabled { id, .. } | Self::Delete { id } => (Some(id), None),
        };
        if let Some(id) = id {
            uuid::Uuid::parse_str(id).map_err(|_| invalid("invalid watch id".to_owned()))?;
        }
        if let Some((name, ir)) = request {
            if name.trim().is_empty() {
                return Err(invalid("Watch name is required".to_owned()));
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
        .load_document("watches")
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

#[cfg(test)]
mod typed_tests {
    use super::*;
    use crate::api::{Command, Engine, TaskState};
    use crate::event_payload::TaskEventPayload;
    use crate::queries::{Query, QueryResponse};
    use domain::*;

    fn request() -> CreateWatchRequest {
        CreateWatchRequest {
            name: "監視の契約".into(),
            ir: ExecutionIr {
                version: 1,
                schedule: EverySchedule {
                    every: "60s".into(),
                },
                steps: vec![
                    ExecutionStep::Call(CallStep {
                        id: "cpu".into(),
                        call: PrimitiveName::GetState,
                        args: GetStateArgs {
                            device: "router-a".into(),
                            resource: WatchResource::Cpu,
                        },
                    }),
                    ExecutionStep::When(WhenStep {
                        when: Comparison {
                            left: Reference {
                                path: "cpu.usage".into(),
                            },
                            operator: ComparisonOperator::Gt,
                            right: 80.0,
                        },
                        then_actions: vec![
                            NotificationAction {
                                call: "notify".into(),
                                args: NotificationArgs {
                                    message: "CPU警告\n確認してください".into(),
                                },
                            },
                            NotificationAction {
                                call: "notify".into(),
                                args: NotificationArgs {
                                    message: "追加通知".into(),
                                },
                            },
                        ],
                    }),
                ],
            },
        }
    }
    fn wait(engine: &Arc<Engine>, id: &str) -> crate::api::Snapshot {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        loop {
            let snapshot = engine.query(id).unwrap();
            if matches!(
                snapshot.state,
                TaskState::Completed
                    | TaskState::Failed
                    | TaskState::Cancelled
                    | TaskState::Unknown
            ) {
                return snapshot;
            }
            assert!(std::time::Instant::now() < deadline, "watch task timed out");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }
    fn change(engine: &Arc<Engine>, mutation: WatchMutation) -> (String, WatchChangeRecord) {
        let id = engine.submit(Command::MutateWatch { mutation }).unwrap();
        let snapshot = wait(engine, &id);
        assert_eq!(snapshot.state, TaskState::Completed, "{}", snapshot.result);
        assert!(snapshot.result.is_empty());
        assert_eq!(
            snapshot
                .events
                .iter()
                .filter(|e| e.kind == crate::event_kind::TaskEventKind::WatchChanged)
                .count(),
            1
        );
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
    struct ReentrantStop {
        engine: std::sync::Weak<Engine>,
        armed: AtomicBool,
        task: std::sync::OnceLock<String>,
    }
    impl crate::api::EventListener for ReentrantStop {
        fn on_event(&self, event: crate::api::TaskEvent) {
            if event.kind == crate::event_kind::TaskEventKind::Queued
                && self.armed.swap(false, Ordering::SeqCst)
            {
                self.task
                    .set(
                        self.engine
                            .upgrade()
                            .unwrap()
                            .submit(Command::StopWatch)
                            .unwrap(),
                    )
                    .unwrap();
            }
        }
    }
    #[test]
    fn queued_listener_reentry_preserves_watch_control_submission_order() {
        let engine = crate::api::test_engine();
        let listener = Arc::new(ReentrantStop {
            engine: Arc::downgrade(&engine),
            armed: AtomicBool::new(true),
            task: std::sync::OnceLock::new(),
        });
        engine.subscribe(listener.clone());
        let start = engine.submit(Command::StartWatch).unwrap();
        assert_eq!(wait(&engine, &start).state, TaskState::Completed);
        assert_eq!(
            wait(&engine, listener.task.get().unwrap()).state,
            TaskState::Completed
        );
        let create = engine
            .submit(Command::MutateWatch {
                mutation: WatchMutation::Create { request: request() },
            })
            .unwrap();
        assert_eq!(
            wait(&engine, &create).state,
            TaskState::Failed,
            "reentrant stop must execute after the earlier start"
        );
        assert!(list(&engine).is_empty());
    }
    #[test]
    fn typed_watch_mutations_validate_journal_and_reload_canonical_definitions() {
        let path =
            std::env::temp_dir().join(format!("mikomai-test-watch-typed-{}", uuid::Uuid::new_v4()));
        let owner = Arc::new(crate::MikomaiService::at(&path));
        let engine = Arc::new(Engine::new(owner.clone()));
        let reader = Arc::new(Engine::new(Arc::new(crate::MikomaiService::at(&path))));
        assert!(list(&engine).is_empty());
        for mutation in [
            WatchMutation::Delete { id: "bad".into() },
            WatchMutation::Create {
                request: CreateWatchRequest {
                    name: " ".into(),
                    ..request()
                },
            },
            WatchMutation::Create {
                request: CreateWatchRequest {
                    ir: ExecutionIr {
                        version: 2,
                        ..request().ir
                    },
                    ..request()
                },
            },
        ] {
            assert_eq!(
                engine
                    .submit(Command::MutateWatch { mutation })
                    .unwrap_err()
                    .code,
                crate::error::ErrorCode::InvalidInput
            );
        }
        let inactive = engine
            .submit(Command::MutateWatch {
                mutation: WatchMutation::Create { request: request() },
            })
            .unwrap();
        assert_eq!(wait(&engine, &inactive).state, TaskState::Failed);
        assert!(list(&engine).is_empty());
        assert_eq!(
            wait(&engine, &engine.submit(Command::StartWatch).unwrap()).state,
            TaskState::Completed
        );
        let rejected_owner = wait(&reader, &reader.submit(Command::StartWatch).unwrap());
        assert_eq!(rejected_owner.state, TaskState::Failed);
        assert!(rejected_owner.result.contains("owned by another service"));
        let (task, created) = change(&engine, WatchMutation::Create { request: request() });
        let definition = created.definition.unwrap();
        assert_eq!(definition.ir, request().ir);
        assert_eq!(list(&reader), vec![definition.clone()]);
        let journal = reader.query(&task).unwrap();
        assert_eq!(journal.state, TaskState::Completed);
        assert!(journal.events.iter().any(|e| matches!(&e.payload, TaskEventPayload::WatchChange { change } if change.id == definition.id.to_string())));
        let id = definition.id.to_string();
        let (_, disabled) = change(
            &engine,
            WatchMutation::SetEnabled {
                id: id.clone(),
                enabled: false,
            },
        );
        assert_eq!(disabled.definition.unwrap().status, WatchStatus::Disabled);
        let update = UpdateWatchRequest {
            name: "更新した監視".into(),
            ir: request().ir,
        };
        let (_, updated) = change(
            &engine,
            WatchMutation::Update {
                id: id.clone(),
                request: update.clone(),
            },
        );
        let updated = updated.definition.unwrap();
        assert_eq!(updated.name, update.name);
        assert_eq!(updated.status, WatchStatus::Disabled);
        assert_eq!(list(&reader), vec![updated]);
        let (_, enabled) = change(
            &engine,
            WatchMutation::SetEnabled {
                id: id.clone(),
                enabled: true,
            },
        );
        assert_eq!(enabled.definition.unwrap().status, WatchStatus::Enabled);
        let concurrent: Vec<_> = (0..2)
            .map(|_| {
                engine
                    .submit(Command::MutateWatch {
                        mutation: WatchMutation::Create { request: request() },
                    })
                    .unwrap()
            })
            .collect();
        for task in concurrent {
            assert_eq!(wait(&engine, &task).state, TaskState::Completed);
        }
        assert_eq!(list(&reader).len(), 3);
        for watch in list(&engine) {
            let (_, deleted) = change(
                &engine,
                WatchMutation::Delete {
                    id: watch.id.to_string(),
                },
            );
            assert!(deleted.definition.is_none());
        }
        assert!(list(&reader).is_empty());
        assert_eq!(
            wait(&engine, &engine.submit(Command::StopWatch).unwrap()).state,
            TaskState::Completed
        );
        assert_eq!(
            wait(&reader, &reader.submit(Command::StartWatch).unwrap()).state,
            TaskState::Completed
        );
        assert_eq!(
            wait(&reader, &reader.submit(Command::StopWatch).unwrap()).state,
            TaskState::Completed
        );
        owner
            .save_internal("watches", &serde_json::json!({"invalid":true}))
            .unwrap();
        assert!(
            matches!(reader.query_request(Query::LoadWatches), Err(e) if e.code == crate::error::ErrorCode::Storage)
        );
    }
}

#[cfg(all(test, unix))]
mod worker_tests {
    use super::*;
    use crate::api::{EventListener, Snapshot, TaskEvent, TaskState};
    use domain::*;
    use std::os::unix::fs::PermissionsExt;
    #[derive(Default)]
    struct Events(Mutex<Vec<TaskEvent>>);
    impl EventListener for Events {
        fn on_event(&self, event: TaskEvent) {
            self.0.lock().unwrap().push(event);
        }
    }
    fn wait(engine: &Engine, task: &str) -> Snapshot {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
        loop {
            let snapshot = engine.query(task).unwrap();
            if snapshot.state.is_terminal() {
                return snapshot;
            }
            assert!(std::time::Instant::now() < deadline, "watch task timed out");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }
    fn control(engine: &Arc<Engine>, command: Command) -> Snapshot {
        let snapshot = wait(engine, &engine.submit(command).unwrap());
        assert_eq!(snapshot.state, TaskState::Completed, "{}", snapshot.result);
        snapshot
    }
    fn result(snapshot: &Snapshot) -> WatchRunResult {
        snapshot
            .events
            .iter()
            .find_map(|e| match &e.payload {
                crate::event_payload::TaskEventPayload::WatchRun { result } => Some(result.clone()),
                _ => None,
            })
            .expect("missing typed watch run")
    }
    #[test]
    fn native_watch_runs_are_journaled_cancelled_drained_and_handed_over() {
        let root = std::env::temp_dir().join(format!(
            "mikomai-test-watch-worker-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let worker = root.join("worker.py");
        let script = r#"#!/usr/bin/env python3
import sys,json,pathlib
root=pathlib.Path(__ROOT__)
for line in sys.stdin:
    req=json.loads(line)
    with (root/'calls').open('a') as f: f.write(req['op']+'\n')
    mode=(root/'mode').read_text()
    payload={'output':'CPU utilization for five seconds: 90%/0%'}
    status='completed'
    if mode=='invalid': payload={'output':'usage unavailable'}
    if mode=='block':
        (root/'started').write_text(req['id'])
        cancel=json.loads(sys.stdin.readline())
        assert cancel['op']=='cancel'
        status='cancelled'
        payload={'error':'監視を中止しました'}
    print(json.dumps({'version':1,'id':req['id'],'status':status,'payload':payload},ensure_ascii=False),flush=True)
"#.replace("__ROOT__", &serde_json::to_string(&root.to_string_lossy()).unwrap());
        std::fs::write(&worker, script).unwrap();
        std::fs::set_permissions(&worker, std::fs::Permissions::from_mode(0o700)).unwrap();
        std::fs::write(root.join("mode"), "good").unwrap();
        let owner = Arc::new(crate::MikomaiService::at(root.join("db")));
        owner
            .device_workers
            .set(Ok(Arc::new(
                mikomai_adapters::device_worker::WorkerPool::new(&worker),
            )))
            .ok()
            .unwrap();
        let client = Arc::new(crate::MikomaiService::at(root.join("db")));
        client
            .device_workers
            .set(Ok(Arc::new(
                mikomai_adapters::device_worker::WorkerPool::new(&worker),
            )))
            .ok()
            .unwrap();
        let engine = Arc::new(Engine::new(owner.clone()));
        let reader = Arc::new(Engine::new(client));
        let events = Arc::new(Events::default());
        engine.subscribe(events.clone());
        let connection = uuid::Uuid::new_v4().to_string();
        owner.save_document("connections", &serde_json::json!([{"id":connection,"name":"fixture","host":"192.0.2.10","username":"admin","deviceType":"cisco_ios","connectionType":"SSH","port":"22"}])).unwrap();
        control(&engine, Command::StartWatch);
        control(&engine, Command::StartWatch);
        let request = CreateWatchRequest {
            name: "CPU監視".into(),
            ir: ExecutionIr {
                version: 1,
                schedule: EverySchedule {
                    every: "60s".into(),
                },
                steps: vec![
                    ExecutionStep::Call(CallStep {
                        id: "cpu".into(),
                        call: PrimitiveName::GetState,
                        args: GetStateArgs {
                            device: "fixture".into(),
                            resource: WatchResource::Cpu,
                        },
                    }),
                    ExecutionStep::When(WhenStep {
                        when: Comparison {
                            left: Reference {
                                path: "cpu.usage".into(),
                            },
                            operator: ComparisonOperator::Gt,
                            right: 80.0,
                        },
                        then_actions: vec![NotificationAction {
                            call: "notify".into(),
                            args: NotificationArgs {
                                message: "CPU警告\n確認してください".into(),
                            },
                        }],
                    }),
                ],
            },
        };
        let created = control(
            &engine,
            Command::MutateWatch {
                mutation: WatchMutation::Create {
                    request: request.clone(),
                },
            },
        );
        let id = created
            .events
            .iter()
            .find_map(|e| match &e.payload {
                crate::event_payload::TaskEventPayload::WatchChange { change } => {
                    Some(change.id.clone())
                }
                _ => None,
            })
            .unwrap();
        let success = control(
            &engine,
            Command::RunWatch {
                watch_id: id.clone(),
            },
        );
        let completed = result(&success);
        assert_eq!(completed.outcome, WatchRunOutcome::Completed);
        assert_eq!(
            completed.record.as_ref().unwrap().notifications[0].message,
            "CPU警告\n確認してください"
        );
        assert_eq!(
            serde_json::to_value(reader.query(&success.task_id).unwrap()).unwrap(),
            serde_json::to_value(&success).unwrap()
        );
        assert!(events.0.lock().unwrap().iter().any(|e| e.task_id == success.task_id && matches!(&e.payload, crate::event_payload::TaskEventPayload::WatchRun { result } if result.outcome == WatchRunOutcome::Completed)));
        std::fs::write(root.join("mode"), "invalid").unwrap();
        let failed = wait(
            &engine,
            &engine
                .submit(Command::RunWatch {
                    watch_id: id.clone(),
                })
                .unwrap(),
        );
        assert_eq!(failed.state, TaskState::Failed);
        assert_eq!(result(&failed).outcome, WatchRunOutcome::Failed);
        assert!(result(&failed).record.unwrap().error.is_some());
        std::fs::write(root.join("mode"), "block").unwrap();
        let blocked_id = engine
            .submit(Command::RunWatch {
                watch_id: id.clone(),
            })
            .unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while !root.join("started").exists() {
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let denied = wait(&reader, &reader.submit(Command::StartWatch).unwrap());
        assert_eq!(denied.state, TaskState::Failed);
        control(&engine, Command::StopWatch);
        let cancelled = engine.query(&blocked_id).unwrap();
        assert_eq!(cancelled.state, TaskState::Cancelled);
        assert_eq!(result(&cancelled).outcome, WatchRunOutcome::Cancelled);
        assert_eq!(
            serde_json::to_value(reader.query(&blocked_id).unwrap()).unwrap(),
            serde_json::to_value(&cancelled).unwrap()
        );
        let notification_count = || {
            events
                .0
                .lock()
                .unwrap()
                .iter()
                .filter(|event| event.kind == crate::event_kind::TaskEventKind::WatchRun)
                .count()
        };
        let notifications = notification_count();
        std::thread::sleep(std::time::Duration::from_millis(1_100));
        assert_eq!(
            notification_count(),
            notifications,
            "events continued after stop"
        );
        std::fs::write(root.join("mode"), "good").unwrap();
        let background = Arc::new(Events::default());
        reader.subscribe(background.clone());
        control(&reader, Command::StartWatch);
        let mut request = request;
        request.ir.schedule.every = "1s".into();
        control(
            &reader,
            Command::MutateWatch {
                mutation: WatchMutation::Update {
                    id: id.clone(),
                    request: UpdateWatchRequest {
                        name: request.name,
                        ir: request.ir,
                    },
                },
            },
        );
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        loop {
            if background.0.lock().unwrap().iter().any(|e| matches!(&e.payload, crate::event_payload::TaskEventPayload::WatchRun { result } if result.outcome == WatchRunOutcome::Completed)) { break; }
            assert!(
                std::time::Instant::now() < deadline,
                "background watch did not execute"
            );
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        control(&reader, Command::StopWatch);
        let calls = std::fs::read_to_string(root.join("calls")).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(1_100));
        assert_eq!(std::fs::read_to_string(root.join("calls")).unwrap(), calls);
        assert!(calls.lines().all(|op| op == "show"));
        let snapshots: Vec<_> = background
            .0
            .lock()
            .unwrap()
            .iter()
            .filter(|e| {
                matches!(
                    e.payload,
                    crate::event_payload::TaskEventPayload::WatchRun { .. }
                )
            })
            .map(|e| reader.query(&e.task_id).unwrap())
            .collect();
        assert!(!snapshots.is_empty());
        assert!(snapshots.iter().all(|s| s.state.is_terminal()));
        let definitions = load_definitions(&owner).unwrap();
        assert!(definitions[0].history.len() >= 4);
        control(&engine, Command::StartWatch);
        control(
            &engine,
            Command::MutateWatch {
                mutation: WatchMutation::SetEnabled {
                    id: id.clone(),
                    enabled: false,
                },
            },
        );
        let skipped = control(&engine, Command::RunWatch { watch_id: id });
        assert_eq!(result(&skipped).outcome, WatchRunOutcome::Skipped);
        assert!(result(&skipped).record.is_none());
        control(&engine, Command::StopWatch);
    }
}
