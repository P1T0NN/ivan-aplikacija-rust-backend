use crate::errors::AppError;

#[derive(Debug, thiserror::Error)]
pub enum ResendError {
    /// Resend rejected the email or could not be reached (bad API key, unverified domain, network, quota).
    #[error(transparent)]
    Send(resend_rs::Error),
}

impl From<ResendError> for AppError {
    fn from(error: ResendError) -> Self {
        match error {
            // Our config or Resend's side failed, not the caller's input: log it, return a generic 500.
            ResendError::Send(error) => Self::internal(error),
        }
    }
}
