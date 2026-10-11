//! Stable error categories at the application boundary. Messages are display data.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    InvalidInput,
    NotFound,
    InvalidState,
    Cancelled,
    Timeout,
    Unknown,
    Storage,
    Internal,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct AppError {
    pub code: ErrorCode,
    pub retryable: bool,
    pub user_message: String,
}
impl AppError {
    pub fn new(code: ErrorCode, retryable: bool, message: impl Into<String>) -> Self {
        Self {
            code,
            retryable,
            user_message: message.into(),
        }
    }
    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::NotFound, false, message)
    }
    pub fn invalid_state(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::InvalidState, false, message)
    }
    pub fn storage(message: impl Into<String>) -> Self {
        // Repeating a command after a journal failure may duplicate an operation.
        Self::new(ErrorCode::Storage, false, message)
    }
    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::Internal, false, message)
    }
}
impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.user_message)
    }
}
impl std::error::Error for AppError {}
// Transitional conversion for legacy native execution and CLI display callers.
impl From<AppError> for String {
    fn from(error: AppError) -> Self {
        error.user_message
    }
}
