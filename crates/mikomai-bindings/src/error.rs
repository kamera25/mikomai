// Typed application errors exposed over UniFFI.
#[derive(Debug, uniffi::Enum)]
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
#[derive(Debug, uniffi::Error)]
pub enum AppError {
    Failure {
        code: ErrorCode,
        retryable: bool,
        user_message: String,
    },
}
impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Failure { user_message, .. } => f.write_str(user_message),
        }
    }
}
impl std::error::Error for AppError {}
impl From<mikomai_app::error::AppError> for AppError {
    fn from(error: mikomai_app::error::AppError) -> Self {
        use mikomai_app::error::ErrorCode as E;
        let code = match error.code {
            E::InvalidInput => ErrorCode::InvalidInput,
            E::NotFound => ErrorCode::NotFound,
            E::InvalidState => ErrorCode::InvalidState,
            E::Cancelled => ErrorCode::Cancelled,
            E::Timeout => ErrorCode::Timeout,
            E::Unknown => ErrorCode::Unknown,
            E::Storage => ErrorCode::Storage,
            E::Internal => ErrorCode::Internal,
        };
        Self::Failure {
            code,
            retryable: error.retryable,
            user_message: error.user_message,
        }
    }
}
