use crate::errors::AppError;

/// Every way reading the Better Auth session can fail. A missing, fake or expired cookie is NOT an error:
/// that just means "not logged in" (`Ok(None)`).
#[derive(Debug, thiserror::Error)]
pub enum AuthError {
    /// HMAC rejected BETTER_AUTH_SECRET as a key. Should never happen (HMAC accepts any key length).
    #[error("invalid BETTER_AUTH_SECRET")]
    InvalidSecret,

    /// Any database failure. `#[from]` lets `?` convert a `sqlx::Error` into this automatically.
    #[error(transparent)]
    Db(#[from] sqlx::Error),
}

impl From<AuthError> for AppError {
    fn from(e: AuthError) -> Self {
        // No `_ =>` arm: adding a variant breaks the build until it is mapped here.
        match e {
            AuthError::InvalidSecret => AppError::internal(e),
            AuthError::Db(e) => AppError::internal(e),
        }
    }
}
