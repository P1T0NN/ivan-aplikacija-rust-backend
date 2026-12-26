use crate::errors::AppError;

/// Every way reading the caller's Better Auth JWT can fail. A missing, fake, expired or wrongly signed token is NOT
/// an error: that just means "not logged in" (`Ok(None)`).
#[derive(Debug, thiserror::Error)]
pub enum AuthError {
    /// Fetching Better Auth's public keys ({BETTER_AUTH_URL}/api/auth/jwks) failed: Better Auth is down,
    /// unreachable, or answered with something that is not a key set.
    #[error("could not fetch Better Auth's public keys: {0}")]
    JwksFetch(#[from] reqwest::Error),
}

impl From<AuthError> for AppError {
    fn from(e: AuthError) -> Self {
        // No `_ =>` arm: adding a variant breaks the build until it is mapped here.
        match e {
            AuthError::JwksFetch(e) => AppError::internal(e),
        }
    }
}
