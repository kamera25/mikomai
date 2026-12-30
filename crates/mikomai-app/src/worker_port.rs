//! Device worker execution port preserving native `tokio::sync::watch` cancellation.
use crate::error::AppResult;
use serde_json::Value;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use tokio::sync::watch;

pub type WorkerFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

#[derive(Clone, Debug)]
pub struct WorkerResult {
    pub status: String,
    pub payload: Value,
}

pub trait DeviceWorkerPort: Send + Sync {
    fn execute<'a>(
        &'a self,
        request: Value,
        secrets: &'a [String],
        cancel: watch::Receiver<bool>,
    ) -> WorkerFuture<'a, AppResult<WorkerResult>>;
}

pub trait DeviceWorkerPoolPort: Send + Sync {
    fn next(&self) -> Arc<dyn DeviceWorkerPort>;
}
