use crate::errors::AppError;

#[derive(Debug, thiserror::Error)]
pub enum ResendError {
    /// Resend rejected the email or could not be reached (bad API key, unverified domain, network, quota).
    #[error(transparent)]
    Send(resend_rs::Error),
    /// Resend did not answer in time. The email may or may not have been sent.
    #[error("Resend did not answer in time")]
    TimedOut,
}

impl From<ResendError> for AppError {
    fn from(error: ResendError) -> Self {
        match error {
            // Our config or Resend's side failed, not the caller's input: log it, return a generic 500.
            ResendError::Send(error) => Self::internal(error),
            error @ ResendError::TimedOut => Self::internal(error),
        }
    }
}
