//! Structured, credential-free public errors.
use serde::{Deserialize, Serialize};

/// Failure shared by native and browser clients. Messages must not contain request URLs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "code", rename_all = "camelCase")]
pub enum NijikaError {
    #[error("invalid coordinate: {message}")]
    InvalidCoordinate { message: String },
    #[error("invalid configuration: {message}")]
    InvalidConfig { message: String },
    #[error("invalid XML: {message}")]
    Xml { message: String },
    #[error("HTTP status {status}")]
    Http { status: u16 },
    #[error("network request failed (network or CORS restrictions may apply)")]
    Network,
    #[error("request timed out")]
    Timeout,
    #[error("repository not found: {id}")]
    RepositoryNotFound { id: String },
}

impl NijikaError {
    /// Whether a bounded retry may succeed.
    pub fn is_retryable(&self) -> bool {
        matches!(
            self,
            Self::Network
                | Self::Timeout
                | Self::Http {
                    status: 408 | 429 | 500..=599
                }
        )
    }
}

/// Nijika result type.
pub type Result<T> = std::result::Result<T, NijikaError>;
