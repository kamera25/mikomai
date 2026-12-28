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

pub type AppResult<T> = Result<T, AppError>;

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
    pub fn invalid_input(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::InvalidInput, false, message)
    }
    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::NotFound, false, message)
    }
    pub fn invalid_state(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::InvalidState, false, message)
    }
    pub fn cancelled(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::Cancelled, false, message)
    }
    pub fn timeout(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::Timeout, true, message)
    }
    pub fn unknown(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::Unknown, false, message)
    }
    pub fn storage(message: impl Into<String>) -> Self {
        // Repeating a command after a journal failure may duplicate an operation.
        Self::new(ErrorCode::Storage, false, message)
    }
    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::Internal, false, message)
    }
    pub(crate) fn into_core(self) -> mikomai_core::error::CoreError {
        use mikomai_core::error::CoreErrorKind as C;
        let kind = match self.code {
            ErrorCode::InvalidInput => C::InvalidInput,
            ErrorCode::NotFound => C::NotFound,
            ErrorCode::InvalidState => C::Unsupported,
            _ => C::Internal,
        };
        mikomai_core::error::CoreError::new(kind, self.user_message)
    }
    pub(crate) fn into_adapter(self) -> mikomai_adapters::error::AdapterError {
        use mikomai_adapters::error::AdapterErrorKind as A;
        let kind = match self.code {
            ErrorCode::InvalidInput => A::InvalidInput,
            ErrorCode::NotFound => A::NotFound,
            ErrorCode::InvalidState => A::InvalidState,
            ErrorCode::Cancelled => A::Cancelled,
            ErrorCode::Timeout => A::Timeout,
            ErrorCode::Storage => A::Storage,
            ErrorCode::Unknown | ErrorCode::Internal => A::Internal,
        };
        mikomai_adapters::error::AdapterError::new(kind, self.user_message)
    }
    pub(crate) fn from_legacy_message(message: impl Into<String>) -> Self {
        let message = message.into();
        if message.starts_with("unknown:") {
            Self::unknown(message)
        } else if message == "cancelled" {
            Self::cancelled(message)
        } else {
            Self::internal(message)
        }
    }
}
impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.user_message)
    }
}
impl std::error::Error for AppError {}
impl From<mikomai_core::error::CoreError> for AppError {
    fn from(error: mikomai_core::error::CoreError) -> Self {
        use mikomai_core::error::CoreErrorKind as C;
        match error.kind {
            C::InvalidInput | C::Validation => Self::invalid_input(error.message),
            C::NotFound => Self::not_found(error.message),
            C::Unsupported => Self::invalid_state(error.message),
            C::Protocol | C::Internal => Self::internal(error.message),
        }
    }
}
impl From<mikomai_adapters::error::AdapterError> for AppError {
    fn from(error: mikomai_adapters::error::AdapterError) -> Self {
        use mikomai_adapters::error::AdapterErrorKind as A;
        match error.kind {
            A::InvalidInput => Self::invalid_input(error.message),
            A::NotFound => Self::not_found(error.message),
            A::InvalidState => Self::invalid_state(error.message),
            A::Cancelled => Self::cancelled(error.message),
            A::Timeout => Self::timeout(error.message),
            A::Storage => Self::storage(error.message),
            A::Unavailable
            | A::Secret
            | A::Network
            | A::Device
            | A::Serialization
            | A::LockPoisoned
            | A::Internal => Self::internal(error.message),
        }
    }
}
// Transitional conversion for legacy native execution and CLI display callers.
impl From<AppError> for String {
    fn from(error: AppError) -> Self {
        error.user_message
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructors_set_expected_codes_and_retryability() {
        let invalid = AppError::invalid_input("bad");
        assert_eq!(invalid.code, ErrorCode::InvalidInput);
        assert!(!invalid.retryable);
        assert_eq!(invalid.user_message, "bad");

        let cancelled = AppError::cancelled("stopped");
        assert_eq!(cancelled.code, ErrorCode::Cancelled);
        assert!(!cancelled.retryable);

        let timeout = AppError::timeout("slow");
        assert_eq!(timeout.code, ErrorCode::Timeout);
        assert!(timeout.retryable);

        let unknown = AppError::unknown("unclear");
        assert_eq!(unknown.code, ErrorCode::Unknown);
        assert!(!unknown.retryable);
    }

    #[test]
    fn from_legacy_message_preserves_unknown_and_cancelled_classifications() {
        assert_eq!(
            AppError::from_legacy_message("unknown: broker timeout").code,
            ErrorCode::Unknown
        );
        assert_eq!(
            AppError::from_legacy_message("cancelled").code,
            ErrorCode::Cancelled
        );
        assert_eq!(
            AppError::from_legacy_message("something failed").code,
            ErrorCode::Internal
        );
    }
}
