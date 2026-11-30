use crate::errors::{AppError, FieldError};

#[derive(Debug, thiserror::Error)]
pub enum NewsletterError {
    #[error("email address is already registered")]
    AlreadyRegistered,
    #[error("enter a valid email address")]
    InvalidEmail,
    #[error(transparent)]
    Db(sqlx::Error),
}

impl From<sqlx::Error> for NewsletterError {
    fn from(error: sqlx::Error) -> Self {
        match error.as_database_error().and_then(|error| error.constraint()) {
            Some("newsletterSubscriberPkey") => Self::AlreadyRegistered,
            Some("newsletterSubscriberEmailNormalized") => Self::InvalidEmail,
            Some(_) | None => Self::Db(error),
        }
    }
}

impl From<NewsletterError> for AppError {
    fn from(error: NewsletterError) -> Self {
        match error {
            NewsletterError::AlreadyRegistered => Self::Conflict(error.to_string()),
            NewsletterError::InvalidEmail => {
                Self::Validation(vec![FieldError::new("email", error.to_string())])
            }
            NewsletterError::Db(error) => Self::internal(error),
        }
    }
}
