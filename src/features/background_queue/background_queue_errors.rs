use tokio::sync::mpsc::error::TrySendError;

use crate::errors::AppError;

#[derive(Debug, thiserror::Error)]
pub enum BackgroundQueueError {
    #[error("background queue is full")]
    Full,

    #[error("background queue is closed")]
    Closed,
}

impl<T> From<TrySendError<T>> for BackgroundQueueError {
    fn from(error: TrySendError<T>) -> Self {
        match error {
            TrySendError::Full(_) => Self::Full,
            TrySendError::Closed(_) => Self::Closed,
        }
    }
}

impl From<BackgroundQueueError> for AppError {
    fn from(error: BackgroundQueueError) -> Self {
        match error {
            BackgroundQueueError::Full | BackgroundQueueError::Closed => Self::internal(error),
        }
    }
}
