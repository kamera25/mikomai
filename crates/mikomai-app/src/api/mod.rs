//! Synchronous submission/query/cancellation with ordered recoverable events.
mod context;
mod engine;
pub(crate) mod run;
mod types;

pub use crate::event_kind::TaskEventKind;
pub use crate::event_payload::TaskEventPayload;
pub use context::current_engine;
pub(crate) use context::{
    current_task_id, current_task_slot, lock_audit, reclaim_task_slot, release_task_slot,
    TaskContext,
};
pub use engine::Engine;
pub use types::{Command, EventListener, Snapshot, TaskEvent, TaskOutcome, TaskState};

/// Each test owns its canonical database and app data directory.
#[cfg(test)]
pub(crate) fn test_engine() -> std::sync::Arc<Engine> {
    let root = std::env::temp_dir().join(format!("mikomai-test-engine-{}", uuid::Uuid::new_v4()));
    std::sync::Arc::new(Engine::new(std::sync::Arc::new(
        crate::service::MikomaiService::at(root.join("mikomai.sqlite3")).with_data_dir(root),
    )))
}

#[cfg(test)]
mod tests;
