use crate::errors::AppError;

#[derive(Debug, thiserror::Error)]
pub enum JobError {
    #[error(transparent)]
    Db(#[from] sqlx::Error),
    /// The job's inputs could not be turned into JSON for the "payload" column.
    #[error(transparent)]
    Payload(serde_json::Error),
}

impl From<JobError> for AppError {
    fn from(error: JobError) -> Self {
        match error {
            JobError::Db(error) => Self::internal(error),
            JobError::Payload(error) => Self::internal(error),
        }
    }
}
