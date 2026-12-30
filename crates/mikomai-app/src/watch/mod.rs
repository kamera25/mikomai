//! Service-owned scheduled task runtime, multi-step read-only execution, Nev fallback, and chat proposals.
use crate::error::{AppError, AppResult};
mod execution;
mod mutations;
mod proposal;
#[cfg(test)]
mod tests;

pub(crate) use execution::{register_task_from_history, rerun_agent_task_deterministic, run};
pub use execution::{WatchRunOutcome, WatchRunResult};
pub use mikomai_core::watch as domain;
pub(crate) use mutations::load_definitions;
pub use mutations::{WatchChangeRecord, WatchMutation};
pub(crate) use proposal::maybe_propose_from_chat;

use crate::api::{Command, Engine};
use std::collections::HashMap;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use tokio::{
    sync::{watch, Notify},
    task::JoinHandle,
};

pub(super) const STORE_DOC_KEY: &str = "scheduled_tasks";

pub(crate) struct WatchController {
    runtime: Arc<WatchRuntime>,
    stop: watch::Sender<bool>,
    driver: Option<JoinHandle<()>>,
}
struct WatchOwnerLease {
    _file: std::fs::File,
}

impl WatchOwnerLease {
    fn try_acquire(database: &std::path::Path) -> AppResult<Self> {
        let database = std::fs::canonicalize(database)
            .map_err(|e| AppError::internal(format!("watch store path: {e}")))?;
        let mut name = database.as_os_str().to_owned();
        name.push(".watch-owner.lock");
        let file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(std::path::Path::new(&name))
            .map_err(|e| AppError::internal(format!("watch owner lock: {e}")))?;
        file.try_lock()
            .map_err(|_| AppError::internal("Watch scheduler is owned by another service"))?;
        Ok(Self { _file: file })
    }
}

pub(super) struct WatchRuntime {
    pub(super) service: Arc<mikomai_adapters::watch::PortableWatchService>,
    pub(super) active: AtomicBool,
    pub(super) jobs: Mutex<HashMap<String, String>>,
    pub(super) idle: Notify,
    _owner: WatchOwnerLease,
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
fn state_for(service: &crate::MikomaiService) -> Arc<Mutex<Option<WatchController>>> {
    service
        .watch_runtime
        .get_or_init(|| Arc::new(Mutex::new(None)))
        .clone()
}
pub(super) fn active_runtime_for(service: &crate::MikomaiService) -> AppResult<Arc<WatchRuntime>> {
    let owner = state_for(service);
    let state = owner
        .lock()
        .map_err(|_| AppError::internal("Task runtime state is unavailable"))?;
    state
        .as_ref()
        .filter(|s| s.runtime.active.load(Ordering::SeqCst))
        .map(|s| s.runtime.clone())
        .ok_or_else(|| AppError::invalid_state("Task scheduler has not been started"))
}
pub(crate) fn start(engine: &Arc<Engine>) -> AppResult<()> {
    let service = engine.service.clone();
    let owner = state_for(&service);
    let mut state = owner
        .lock()
        .map_err(|_| AppError::internal("Task runtime state is unavailable"))?;
    if state.is_some() {
        return Ok(());
    }
    service.graph()?;
    let lease = WatchOwnerLease::try_acquire(&service.database_path()?)?;
    let watches = load_definitions(&service)?;
    let weak_owner = Arc::downgrade(&service);
    let store = Arc::new(mikomai_adapters::watch::PortableWatchService::with_store(
        watches,
        Arc::new(move |watches| {
            let value = serde_json::to_value(watches)
                .map_err(|e| mikomai_adapters::error::AdapterError::serialization(e.to_string()))?;
            weak_owner
                .upgrade()
                .ok_or_else(|| {
                    mikomai_adapters::error::AdapterError::unavailable(
                        "Task service has been released",
                    )
                })?
                .save_internal(STORE_DOC_KEY, &value)
                .map_err(mikomai_adapters::error::AdapterError::storage)
        }),
    )?);
    let runtime = Arc::new(WatchRuntime {
        service: store,
        active: AtomicBool::new(true),
        jobs: Mutex::new(HashMap::new()),
        idle: Notify::new(),
        _owner: lease,
    });
    let (stop, mut stopped) = watch::channel(false);
    let weak_runtime = Arc::downgrade(&runtime);
    let weak_engine = Arc::downgrade(engine);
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
pub(crate) async fn stop(engine: &Arc<Engine>) -> AppResult<()> {
    let owner = state_for(&engine.service);
    let controller = owner
        .lock()
        .map_err(|_| AppError::internal("Task runtime state is unavailable"))?
        .take();
    if let Some(mut controller) = controller {
        controller.runtime.active.store(false, Ordering::SeqCst);
        controller.stop.send_replace(true);
        if let Some(driver) = controller.driver.take() {
            driver
                .await
                .map_err(|_| AppError::internal("Task scheduler failed to stop"))?;
        }
        let tasks: Vec<_> = controller
            .runtime
            .jobs
            .lock()
            .map_err(|_| AppError::internal("Task jobs unavailable"))?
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
                .map_err(|_| AppError::internal("Task jobs unavailable"))?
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
        .map_err(|_| AppError::internal("Task run terminal journal was not confirmed"))?;
    }
    Ok(())
}
