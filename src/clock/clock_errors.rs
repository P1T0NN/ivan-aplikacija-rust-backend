use crate::errors::AppError;

#[derive(Debug, thiserror::Error)]
pub enum ClockError {
    #[error("duration out of range")]
    OutOfRange,
}

impl From<ClockError> for AppError {
    fn from(e: ClockError) -> Self {
        match e {
            // Durations come from our own config, so out of range is our bug, not bad input.
            ClockError::OutOfRange => AppError::internal(e),
        }
    }
}
