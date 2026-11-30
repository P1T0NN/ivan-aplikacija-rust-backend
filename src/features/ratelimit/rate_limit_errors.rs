use crate::{clock::clock_errors::ClockError, errors::AppError};

/// Every way a ratelimit operation can fail.
#[derive(Debug, thiserror::Error)]
pub enum RateLimitError {
    /// Bucket is empty or locked. The caller should wait `retry_after_secs`.
    #[error("rate limited, retry in {retry_after_secs}s")]
    RateLimited { retry_after_secs: u64 },

    /// Any database failure. `#[from]` lets `?` convert a `sqlx::Error` into this automatically.
    #[error(transparent)]
    Db(#[from] sqlx::Error),

    /// Not logged in, and the request has no IP address or no fingerprint to limit it by.
    #[error("missing client identity")]
    MissingIdentity,

    /// A duration from the rule config was out of range. `#[from]` lets `?` convert a `ClockError` into this.
    #[error(transparent)]
    Clock(#[from] ClockError),
}

impl From<RateLimitError> for AppError {
    fn from(e: RateLimitError) -> Self {
        // No `_ =>` arm: adding a variant breaks the build until it is mapped here.
        match e {
            RateLimitError::RateLimited { retry_after_secs } => AppError::RateLimited { retry_after_secs },
            RateLimitError::Db(e) => AppError::internal(e),
            RateLimitError::MissingIdentity => AppError::BadRequest("missing client identity".to_string()),
            RateLimitError::Clock(e) => AppError::from(e),
        }
    }
}
