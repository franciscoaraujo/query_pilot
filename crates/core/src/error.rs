use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Machine-readable error codes shared across backend and frontend.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ErrorCode {
    ValidationError,
    NotFound,
    ConnectionFailed,
    AuthenticationFailed,
    Timeout,
    SecurityViolation,
    StorageError,
    SecretStoreError,
    UnsupportedDialect,
    InternalError,
}

/// Domain error type used across Query Pilot crates.
#[derive(Debug, Error)]
pub enum AppError {
    #[error("validation error: {0}")]
    Validation(String),

    #[error("resource not found: {0}")]
    NotFound(String),

    #[error("database connection failed: {0}")]
    ConnectionFailed(String),

    #[error("authentication failed: {0}")]
    AuthenticationFailed(String),

    #[error("operation timed out: {0}")]
    Timeout(String),

    #[error("security policy violation: {0}")]
    SecurityViolation(String),

    #[error("local storage error: {0}")]
    Storage(String),

    #[error("secret store error: {0}")]
    SecretStore(String),

    #[error("unsupported database dialect: {0}")]
    UnsupportedDialect(String),

    #[error("internal error: {0}")]
    Internal(String),
}

impl AppError {
    pub fn code(&self) -> ErrorCode {
        match self {
            Self::Validation(_) => ErrorCode::ValidationError,
            Self::NotFound(_) => ErrorCode::NotFound,
            Self::ConnectionFailed(_) => ErrorCode::ConnectionFailed,
            Self::AuthenticationFailed(_) => ErrorCode::AuthenticationFailed,
            Self::Timeout(_) => ErrorCode::Timeout,
            Self::SecurityViolation(_) => ErrorCode::SecurityViolation,
            Self::Storage(_) => ErrorCode::StorageError,
            Self::SecretStore(_) => ErrorCode::SecretStoreError,
            Self::UnsupportedDialect(_) => ErrorCode::UnsupportedDialect,
            Self::Internal(_) => ErrorCode::InternalError,
        }
    }
}

/// Serializable error payload returned by Tauri Commands.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandError {
    pub code: ErrorCode,
    pub message: String,
}

impl From<AppError> for CommandError {
    fn from(err: AppError) -> Self {
        Self {
            code: err.code(),
            message: err.to_string(),
        }
    }
}

pub type AppResult<T> = Result<T, AppError>;
