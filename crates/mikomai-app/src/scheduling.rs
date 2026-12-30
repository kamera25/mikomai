//! Fair execution slots, priority inference, and per-device/advisory exclusion.
use crate::error::{AppError, AppResult};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fs::{File, OpenOptions},
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tokio::sync::{
    watch, Notify, OwnedRwLockReadGuard, OwnedRwLockWriteGuard, OwnedSemaphorePermit, RwLock,
    Semaphore,
};

pub struct TaskScheduler(pub(crate) Arc<Semaphore>);
impl Default for TaskScheduler {
    fn default() -> Self {
        Self(Arc::new(Semaphore::new(5)))
    }
}
impl TaskScheduler {
    pub async fn acquire(
        &self,
        cancel: &mut watch::Receiver<bool>,
    ) -> AppResult<OwnedSemaphorePermit> {
        if *cancel.borrow() {
            return Err(AppError::internal("cancelled"));
        }
        tokio::select! { p=self.0.clone().acquire_owned()=>p.map_err(|_| AppError::internal("scheduler closed")), _=cancel.changed()=>Err(AppError::internal("cancelled")) }
    }
}
#[derive(Clone, Copy, Eq, PartialEq, Ord, PartialOrd)]
pub enum Priority {
    Watch,
    Planner,
    FinalAnswer,
}
struct InferenceState {
    active: bool,
    active_id: u64,
    next: u64,
    queued: Vec<(u64, Priority)>,
}
pub struct InferenceQueue {
    state: Mutex<InferenceState>,
    changed: Notify,
}
impl Default for InferenceQueue {
    fn default() -> Self {
        Self {
            state: Mutex::new(InferenceState {
                active: false,
                active_id: 0,
                next: 0,
                queued: Vec::new(),
            }),
            changed: Notify::new(),
        }
    }
}
pub struct InferenceLease(
    Arc<InferenceQueue>,
    u64,
    Option<tokio::task::JoinHandle<()>>,
);
impl Drop for InferenceLease {
    fn drop(&mut self) {
        if let Some(job) = self.2.take() {
            job.abort();
        }
        crate::sync::lock_recover(&self.0.state).active = false;
        self.0.changed.notify_waiters();
    }
}
struct WaitingInference {
    queue: Arc<InferenceQueue>,
    id: u64,
    claimed: bool,
}
impl Drop for WaitingInference {
    fn drop(&mut self) {
        if !self.claimed {
            crate::sync::lock_recover(&self.queue.state)
                .queued
                .retain(|q| q.0 != self.id);
            self.queue.changed.notify_waiters();
        }
    }
}
impl InferenceQueue {
    pub async fn acquire(
        self: &Arc<Self>,
        priority: Priority,
        cancel: &mut watch::Receiver<bool>,
    ) -> AppResult<InferenceLease> {
        let id = {
            let mut s = crate::sync::lock_or_err(&self.state, "inference queue")
                .map_err(AppError::internal)?;
            s.next += 1;
            let id = s.next;
            s.queued.push((id, priority));
            id
        };
        let mut waiting = WaitingInference {
            queue: self.clone(),
            id,
            claimed: false,
        };
        loop {
            let changed = self.changed.notified();
            tokio::pin!(changed);
            changed.as_mut().enable();
            if *cancel.borrow() {
                return Err(AppError::internal("cancelled"));
            }
            {
                let mut s = crate::sync::lock_or_err(&self.state, "inference queue")
                    .map_err(AppError::internal)?;
                let best = s
                    .queued
                    .iter()
                    .max_by_key(|(id, p)| (*p, std::cmp::Reverse(*id)))
                    .map(|q| q.0);
                if !s.active && best == Some(id) {
                    s.active = true;
                    s.active_id = id;
                    s.queued.retain(|q| q.0 != id);
                    waiting.claimed = true;
                    return Ok(InferenceLease(self.clone(), id, None));
                }
            }
            tokio::select! {_=changed.as_mut()=>{},_=cancel.changed()=>return Err(AppError::cancelled("cancelled"))}
        }
    }
}
#[derive(Default)]
pub struct DeviceLockManager {
    devices: Mutex<HashMap<String, Arc<RwLock<()>>>>,
}
pub enum LocalGuard {
    Read(OwnedRwLockReadGuard<()>),
    Write(OwnedRwLockWriteGuard<()>),
}
pub struct DeviceLease {
    _local: LocalGuard,
    _file: Option<File>,
    pub waited: Duration,
}
impl Drop for DeviceLease {
    fn drop(&mut self) {
        if let Some(file) = &self._file {
            let _ = file.unlock();
        }
    }
}
impl DeviceLockManager {
    pub async fn acquire(
        &self,
        key: &str,
        write: bool,
        serial: bool,
        watch_run: bool,
        lock_root: PathBuf,
        cancel: &mut watch::Receiver<bool>,
    ) -> AppResult<DeviceLease> {
        if *cancel.borrow() {
            return Err(AppError::cancelled("cancelled"));
        }
        let start = Instant::now();
        let exclusive = write || serial;
        let lock = crate::sync::lock_recover(&self.devices)
            .entry(key.into())
            .or_insert_with(|| Arc::new(RwLock::new(())))
            .clone();
        let local = if watch_run {
            if exclusive {
                LocalGuard::Write(
                    lock.try_write_owned()
                        .map_err(|_| AppError::internal("watch skipped: device busy"))?,
                )
            } else {
                LocalGuard::Read(
                    lock.try_read_owned()
                        .map_err(|_| AppError::internal("watch skipped: device busy"))?,
                )
            }
        } else if exclusive {
            LocalGuard::Write(
                tokio::select! {g=lock.write_owned()=>g,_=cancel.changed()=>return Err(AppError::cancelled("cancelled"))},
            )
        } else {
            LocalGuard::Read(
                tokio::select! {g=lock.read_owned()=>g,_=cancel.changed()=>return Err(AppError::cancelled("cancelled"))},
            )
        };
        let file = if exclusive {
            std::fs::create_dir_all(&lock_root).map_err(|e| AppError::internal(e.to_string()))?;
            let hash: String = Sha256::digest(key.as_bytes())
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect();
            let path = lock_root.join(format!("{hash}.lock"));
            let file = OpenOptions::new()
                .create(true)
                .truncate(false)
                .read(true)
                .write(true)
                .open(path)
                .map_err(|e| AppError::internal(e.to_string()))?;
            loop {
                match file.try_lock() {
                    Ok(()) => break,
                    Err(std::fs::TryLockError::WouldBlock) => {
                        if watch_run {
                            return Err(AppError::internal(
                                "watch skipped: device busy in another process",
                            ));
                        }
                        tokio::select! {_=tokio::time::sleep(Duration::from_millis(25))=>{},_=cancel.changed()=>return Err(AppError::cancelled("cancelled"))}
                    }
                    Err(std::fs::TryLockError::Error(e)) => {
                        return Err(AppError::internal(e.to_string()))
                    }
                }
            }
            Some(file)
        } else {
            None
        };
        Ok(DeviceLease {
            _local: local,
            _file: file,
            waited: start.elapsed(),
        })
    }
}

pub fn inference_lease(priority: Priority) -> AppResult<InferenceLease> {
    let context = crate::api::TaskContext::current()
        .ok_or_else(|| AppError::invalid_input("inference context missing"))?;
    let service = context.engine.service.clone();
    let queue = service.inference_queue.clone();
    let mut cancel = context.cancel.clone();
    let mut lease = service.run(queue.acquire(priority, &mut cancel))??;
    crate::llm_runtime::reset_cancellation_for(&service);
    let active_id = lease.1;
    let observed = queue.clone();
    let cancel_service = service.clone();
    lease.2 = Some(service.runtime()?.spawn(context.scope(async move {
        if cancel.changed().await.is_ok() && *cancel.borrow() {
            let state = crate::sync::lock_recover(&observed.state);
            if state.active && state.active_id == active_id {
                crate::llm_runtime::cancel_for(&cancel_service);
            }
        }
    })));
    Ok(lease)
}

pub fn current_cancellation() -> Option<watch::Receiver<bool>> {
    crate::api::TaskContext::current().map(|context| context.cancel)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn five_slots_queue_cancel_and_release() {
        let test_engine = crate::api::test_engine();
        test_engine
            .with_async_scope(async {
                let scheduler = TaskScheduler::default();
                let (sender, mut cancel) = watch::channel(false);
                let mut slots = Vec::new();
                for _ in 0..5 {
                    slots.push(scheduler.acquire(&mut cancel).await.unwrap());
                }
                assert!(tokio::time::timeout(
                    Duration::from_millis(20),
                    scheduler.acquire(&mut cancel)
                )
                .await
                .is_err());
                slots.pop();
                let sixth = scheduler.acquire(&mut cancel).await.unwrap();
                sender.send(true).unwrap();
                assert!(scheduler.acquire(&mut cancel).await.is_err());
                drop(sixth);
            })
            .await
    }
    #[tokio::test]
    async fn inference_priority_fifo_and_pending_cancellation() {
        let test_engine = crate::api::test_engine();
        test_engine
            .with_async_scope(async {
                let queue = Arc::new(InferenceQueue::default());
                let (_keep, mut cancel) = watch::channel(false);
                let first = queue.acquire(Priority::Planner, &mut cancel).await.unwrap();
                let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
                let mut jobs = Vec::new();
                for (label, p) in [
                    ("watch", Priority::Watch),
                    ("planner", Priority::Planner),
                    ("final1", Priority::FinalAnswer),
                    ("final2", Priority::FinalAnswer),
                ] {
                    let q = queue.clone();
                    let tx = tx.clone();
                    let mut c = cancel.clone();
                    jobs.push(tokio::spawn(async move {
                        let _lease = q.acquire(p, &mut c).await.unwrap();
                        tx.send(label).unwrap();
                    }));
                    tokio::task::yield_now().await;
                }
                let (stop, mut cancelled) = watch::channel(false);
                let q = queue.clone();
                let pending =
                    tokio::spawn(
                        async move { q.acquire(Priority::FinalAnswer, &mut cancelled).await },
                    );
                tokio::task::yield_now().await;
                stop.send(true).unwrap();
                assert!(pending.await.unwrap().is_err());
                drop(first);
                let mut order = Vec::new();
                for _ in 0..4 {
                    order.push(
                        tokio::time::timeout(Duration::from_secs(2), rx.recv())
                            .await
                            .unwrap()
                            .unwrap(),
                    );
                }
                assert_eq!(order, ["final1", "final2", "planner", "watch"]);
                for job in jobs {
                    job.await.unwrap();
                }
                assert!(queue.state.lock().unwrap().queued.is_empty());
            })
            .await
    }
    #[tokio::test]
    async fn shared_reads_writer_fairness_serial_and_advisory_exclusion() {
        let test_engine = crate::api::test_engine();
        test_engine
            .with_async_scope(async {
                let manager = Arc::new(DeviceLockManager::default());
                let (_keep, mut cancel) = watch::channel(false);
                let root =
                    std::env::temp_dir().join(format!("mikomai-lock-{}", uuid::Uuid::new_v4()));
                let one = manager
                    .acquire("device:x", false, false, false, root.clone(), &mut cancel)
                    .await
                    .unwrap();
                let two = manager
                    .acquire("device:x", false, false, false, root.clone(), &mut cancel)
                    .await
                    .unwrap();
                let writer = {
                    let manager = manager.clone();
                    let root = root.clone();
                    let mut c = cancel.clone();
                    tokio::spawn(async move {
                        manager
                            .acquire("device:x", true, false, false, root, &mut c)
                            .await
                            .unwrap()
                    })
                };
                tokio::task::yield_now().await;
                assert!(manager
                    .acquire("device:x", false, false, true, root.clone(), &mut cancel)
                    .await
                    .is_err());
                drop(one);
                drop(two);
                let exclusive = writer.await.unwrap();
                let other = DeviceLockManager::default();
                assert!(other
                    .acquire("device:x", true, false, true, root.clone(), &mut cancel)
                    .await
                    .is_err());
                drop(exclusive);
                let serial = manager
                    .acquire("serial:x", false, true, false, root.clone(), &mut cancel)
                    .await
                    .unwrap();
                assert!(manager
                    .acquire("serial:x", false, true, true, root.clone(), &mut cancel)
                    .await
                    .is_err());
                drop(serial);
                assert!(other
                    .acquire("device:x", true, false, true, root.clone(), &mut cancel)
                    .await
                    .is_ok());
                std::fs::remove_dir_all(root).unwrap();
            })
            .await
    }
    #[tokio::test]
    async fn inference_queue_handles_poisoned_mutex() {
        let queue = Arc::new(InferenceQueue::default());
        {
            let poisoned = queue.clone();
            let _ = std::thread::spawn(move || {
                let _guard = poisoned.state.lock().unwrap();
                panic!("poison inference queue");
            })
            .join();
        }
        assert!(queue.state.is_poisoned());

        let (_keep, mut cancel) = watch::channel(false);
        let err = queue
            .acquire(Priority::Planner, &mut cancel)
            .await
            .err()
            .expect("poisoned queue must return Err");
        assert!(err.user_message.contains("unavailable"));

        // Dropping InferenceLease and WaitingInference must not panic/abort on poison.
        let lease = InferenceLease(queue.clone(), 42, None);
        drop(lease);
        let waiting = WaitingInference {
            queue: queue.clone(),
            id: 99,
            claimed: false,
        };
        drop(waiting);
        assert!(!crate::sync::lock_recover(&queue.state).active);
    }

    #[tokio::test]
    async fn device_lock_manager_handles_pre_cancelled_acquire() {
        let manager = Arc::new(DeviceLockManager::default());
        let root = std::env::temp_dir().join(format!("mikomai-lock-{}", uuid::Uuid::new_v4()));
        let (stop, mut cancelled) = watch::channel(true);
        let err = manager
            .acquire(
                "device:cancelled",
                true,
                false,
                false,
                root.clone(),
                &mut cancelled,
            )
            .await
            .err()
            .expect("pre-cancelled acquire must fail");
        assert_eq!(err.code, crate::error::ErrorCode::Cancelled);
        stop.send(false).unwrap();

        let lease = manager
            .acquire(
                "device:acquired",
                false,
                false,
                false,
                root.clone(),
                &mut cancelled,
            )
            .await
            .expect("non-cancelled acquire must succeed");
        drop(lease);
        let _ = std::fs::remove_dir_all(root);
    }
}
