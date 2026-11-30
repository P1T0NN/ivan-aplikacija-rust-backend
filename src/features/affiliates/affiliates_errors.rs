use crate::errors::{AppError, FieldError};

#[derive(Debug, thiserror::Error)]
pub enum AffiliateError {
    #[error("affiliate not found")]
    NotFound,
    #[error("user not found")]
    UserNotFound,
    #[error("user is already an affiliate")]
    AlreadyEnrolled,
    #[error("affiliate code already taken")]
    CodeTaken,
    #[error("use 1 to 64 lowercase letters, digits, hyphens, or underscores")]
    InvalidCode,
    #[error(transparent)]
    Db(sqlx::Error),
}

impl From<sqlx::Error> for AffiliateError {
    fn from(error: sqlx::Error) -> Self {
        match error.as_database_error().and_then(|error| error.constraint()) {
            Some("affiliatePkey") => Self::AlreadyEnrolled,
            Some("affiliateCodeKey") => Self::CodeTaken,
            Some("affiliateCodeFormat") => Self::InvalidCode,
            Some("affiliateUserIdFkey") => Self::UserNotFound,
            Some(_) | None => Self::Db(error),
        }
    }
}

impl From<AffiliateError> for AppError {
    fn from(error: AffiliateError) -> Self {
        match error {
            AffiliateError::NotFound => Self::NotFound("affiliate"),
            AffiliateError::UserNotFound => Self::NotFound("user"),
            error @ (AffiliateError::AlreadyEnrolled | AffiliateError::CodeTaken) => {
                Self::Conflict(error.to_string())
            }
            error @ AffiliateError::InvalidCode => {
                Self::Validation(vec![FieldError::new("affiliateCode", error.to_string())])
            }
            AffiliateError::Db(error) => Self::internal(error),
        }
    }
}
