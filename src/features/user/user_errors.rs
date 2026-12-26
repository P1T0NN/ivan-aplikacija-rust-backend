use crate::{
    errors::{AppError, FieldError},
    features::resend::resend_errors::ResendError,
};

#[derive(Debug, thiserror::Error)]
pub enum UserError {
    // The caller's "user" row is gone (for example the account was just deleted and the JWT has not expired yet).
    #[error("user not found")]
    NotFound,
    // The caller still owns at least one active organization (archived ones are deleted with the account).
    // Also comes from the database trigger "organizationMemberBlockDeleteOwner" if ownership changed in between.
    #[error("transfer or delete the organizations you own before deleting your account")]
    OwnsOrganizations,
    // The caller still leads at least one team in an active organization (archived ones don't count).
    #[error("transfer the leadership of the teams you lead before deleting your account")]
    LeadsTeams,
    // DELETE /me without asking for a code first, or with a code that does not match.
    #[error("the code is incorrect")]
    DeletionCodeInvalid,
    #[error("the code has expired, ask for a new one")]
    DeletionCodeExpired,
    // ACCOUNT_DELETION_CODE_MAX_ATTEMPTS wrong codes were sent: this code no longer works.
    #[error("too many wrong codes, ask for a new one")]
    DeletionCodeTooManyAttempts,
    #[error(transparent)]
    Email(#[from] ResendError),
    #[error(transparent)]
    Db(sqlx::Error),
}

// Picks the right variant for database errors the user mutations expect, by constraint name.
// Every other database error stays Db (a 500).
impl From<sqlx::Error> for UserError {
    fn from(error: sqlx::Error) -> Self {
        match error.as_database_error().and_then(|error| error.constraint()) {
            Some("organizationMemberOwnerRequired") => Self::OwnsOrganizations,
            // The user became a team's lead between the check and the delete.
            Some("teamLeadIdFkey") => Self::LeadsTeams,
            Some(_) | None => Self::Db(error),
        }
    }
}

impl From<UserError> for AppError {
    fn from(error: UserError) -> Self {
        match error {
            UserError::NotFound => Self::NotFound("user"),
            UserError::OwnsOrganizations | UserError::LeadsTeams => Self::Conflict(error.to_string()),
            // Wrong, expired or used-up codes are field errors on "code", so the app can show them under the input.
            UserError::DeletionCodeInvalid
            | UserError::DeletionCodeExpired
            | UserError::DeletionCodeTooManyAttempts => {
                Self::Validation(vec![FieldError::new("code", error.to_string())])
            }
            UserError::Email(error) => error.into(),
            UserError::Db(error) => Self::internal(error),
        }
    }
}
