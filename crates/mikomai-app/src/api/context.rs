//! Task-scoped ownership context propagated across async and blocking work.
use super::engine::Engine;
use crate::error::AppResult;
use serde_json::json;
use std::sync::{Arc, Mutex};
use tokio::sync::watch;

/// Explicitly carried across asynchronous and blocking boundaries. Task-local
/// access exists only while the remaining legacy callbacks lack context args.
#[derive(Clone)]
pub(crate) struct TaskContext {
    pub(crate) id: String,
    pub(crate) cancel: watch::Receiver<bool>,
    pub(crate) engine: Arc<Engine>,
    pub(super) slot: Option<Slot>,
    pub(super) _cancel_owner: Option<Arc<watch::Sender<bool>>>,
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
pub(crate) fn lock_audit(key: &str, phase: &str, waited_ms: u64) -> AppResult<()> {
    let service = TaskContext::current()
        .ok_or_else(|| crate::error::AppError::invalid_state("task context missing"))?
        .engine
        .service
        .clone();
    crate::audit::CanonicalAudit::for_service(service).append(&mikomai_core::audit::record(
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
) -> AppResult<()> {
    if let Some(slot) = slot {
        let engine = TaskContext::current()
            .ok_or_else(|| crate::error::AppError::invalid_state("task context missing"))?
            .engine;
        let permit = engine.scheduler.acquire(cancel).await?;
        *crate::sync::lock_recover(&slot) = Some(permit);
    }
    Ok(())
}
pub(crate) fn current_task_slot() -> Option<Slot> {
    TaskContext::current().and_then(|context| context.slot)
}
