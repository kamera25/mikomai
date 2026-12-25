//! Shared mutex locking helpers with explicit poison policy.
use std::sync::{Mutex, MutexGuard};

/// Acquire a mutex for fallible state access, returning an error if poisoned.
pub(crate) fn lock_or_err<'a, T>(
    mutex: &'a Mutex<T>,
    context: &str,
) -> Result<MutexGuard<'a, T>, String> {
    mutex.lock().map_err(|_| format!("{context} unavailable"))
}

/// Acquire a mutex during cleanup, `Drop`, or permit release without panicking.
pub(crate) fn lock_recover<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}
