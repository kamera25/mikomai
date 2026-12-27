//! Typed errors for SQLite persistence and schema migrations.
use std::fmt;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StoreErrorKind {
    InvalidInput,
    NotFound,
    Io,
    Sqlite,
    Serialization,
    CorruptData,
    LockPoisoned,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StoreError {
    pub kind: StoreErrorKind,
    pub message: String,
}

pub type StoreResult<T> = Result<T, StoreError>;

impl StoreError {
    pub fn new(kind: StoreErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }
    pub fn invalid_input(message: impl Into<String>) -> Self {
        Self::new(StoreErrorKind::InvalidInput, message)
    }
    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new(StoreErrorKind::NotFound, message)
    }
    pub fn io(message: impl Into<String>) -> Self {
        Self::new(StoreErrorKind::Io, message)
    }
    pub fn sqlite(message: impl Into<String>) -> Self {
        Self::new(StoreErrorKind::Sqlite, message)
    }
    pub fn serialization(message: impl Into<String>) -> Self {
        Self::new(StoreErrorKind::Serialization, message)
    }
    pub fn corrupt(message: impl Into<String>) -> Self {
        Self::new(StoreErrorKind::CorruptData, message)
    }
    pub fn lock_poisoned(message: impl Into<String>) -> Self {
        Self::new(StoreErrorKind::LockPoisoned, message)
    }
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for StoreError {}

impl From<rusqlite::Error> for StoreError {
    fn from(error: rusqlite::Error) -> Self {
        Self::sqlite(error.to_string())
    }
}

impl From<std::io::Error> for StoreError {
    fn from(error: std::io::Error) -> Self {
        Self::io(error.to_string())
    }
}

impl From<serde_json::Error> for StoreError {
    fn from(error: serde_json::Error) -> Self {
        Self::serialization(error.to_string())
    }
}

impl From<StoreError> for String {
    fn from(error: StoreError) -> Self {
        error.message
    }
}
