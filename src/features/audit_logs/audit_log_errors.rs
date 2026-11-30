use crate::errors::AppError;

#[derive(Debug, thiserror::Error)]
pub enum AuditLogError {
    #[error(transparent)]
    Db(#[from] sqlx::Error),
}

impl From<AuditLogError> for AppError {
    fn from(error: AuditLogError) -> Self {
        match error {
            AuditLogError::Db(error) => Self::internal(error),
        }
    }
}
