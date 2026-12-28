//! Typed errors for infrastructure adapters (store, secrets, watch, device worker, network).
use mikomai_core::error::CoreError;
use mikomai_store::error::{StoreError, StoreErrorKind};
use std::fmt;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AdapterErrorKind {
    InvalidInput,
    NotFound,
    InvalidState,
    Unavailable,
    Cancelled,
    Timeout,
    Storage,
    Secret,
    Network,
    Device,
    Serialization,
    LockPoisoned,
    Internal,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AdapterError {
    pub kind: AdapterErrorKind,
    pub message: String,
}

pub type AdapterResult<T> = Result<T, AdapterError>;

impl AdapterError {
    pub fn new(kind: AdapterErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }
    pub fn invalid_input(message: impl Into<String>) -> Self {
        Self::new(AdapterErrorKind::InvalidInput, message)
    }
    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new(AdapterErrorKind::NotFound, message)
    }
    pub fn invalid_state(message: impl Into<String>) -> Self {
        Self::new(AdapterErrorKind::InvalidState, message)
    }
    pub fn unavailable(message: impl Into<String>) -> Self {
        Self::new(AdapterErrorKind::Unavailable, message)
    }
    pub fn cancelled(message: impl Into<String>) -> Self {
        Self::new(AdapterErrorKind::Cancelled, message)
    }
    pub fn timeout(message: impl Into<String>) -> Self {
        Self::new(AdapterErrorKind::Timeout, message)
    }
    pub fn storage(message: impl Into<String>) -> Self {
        Self::new(AdapterErrorKind::Storage, message)
    }
    pub fn secret(message: impl Into<String>) -> Self {
        Self::new(AdapterErrorKind::Secret, message)
    }
    pub fn network(message: impl Into<String>) -> Self {
        Self::new(AdapterErrorKind::Network, message)
    }
    pub fn device(message: impl Into<String>) -> Self {
        Self::new(AdapterErrorKind::Device, message)
    }
    pub fn serialization(message: impl Into<String>) -> Self {
        Self::new(AdapterErrorKind::Serialization, message)
    }
    pub fn lock_poisoned(message: impl Into<String>) -> Self {
        Self::new(AdapterErrorKind::LockPoisoned, message)
    }
    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(AdapterErrorKind::Internal, message)
    }
}

impl fmt::Display for AdapterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for AdapterError {}

impl From<CoreError> for AdapterError {
    fn from(error: CoreError) -> Self {
        use mikomai_core::error::CoreErrorKind as C;
        let kind = match error.kind {
            C::InvalidInput | C::Validation => AdapterErrorKind::InvalidInput,
            C::NotFound => AdapterErrorKind::NotFound,
            C::Protocol => AdapterErrorKind::Device,
            C::Unsupported => AdapterErrorKind::Unavailable,
            C::Internal => AdapterErrorKind::Internal,
        };
        Self::new(kind, error.message)
    }
}

impl From<StoreError> for AdapterError {
    fn from(error: StoreError) -> Self {
        let kind = match error.kind {
            StoreErrorKind::InvalidInput => AdapterErrorKind::InvalidInput,
            StoreErrorKind::NotFound => AdapterErrorKind::NotFound,
            StoreErrorKind::Serialization => AdapterErrorKind::Serialization,
            StoreErrorKind::LockPoisoned => AdapterErrorKind::LockPoisoned,
            StoreErrorKind::Io | StoreErrorKind::Sqlite | StoreErrorKind::CorruptData => {
                AdapterErrorKind::Storage
            }
        };
        Self::new(kind, error.message)
    }
}

impl From<AdapterError> for CoreError {
    fn from(error: AdapterError) -> Self {
        use mikomai_core::error::CoreErrorKind as C;
        let kind = match error.kind {
            AdapterErrorKind::InvalidInput => C::InvalidInput,
            AdapterErrorKind::NotFound => C::NotFound,
            AdapterErrorKind::Device => C::Protocol,
            AdapterErrorKind::Unavailable => C::Unsupported,
            _ => C::Internal,
        };
        Self::new(kind, error.message)
    }
}

impl From<AdapterError> for String {
    fn from(error: AdapterError) -> Self {
        error.message
    }
}
