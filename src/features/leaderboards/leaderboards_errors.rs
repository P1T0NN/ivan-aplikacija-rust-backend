use crate::{
    errors::{AppError, FieldError},
    features::{organizations::organizations_errors::OrganizationError, teams::teams_errors::TeamError},
};

#[derive(Debug, thiserror::Error)]
pub enum LeaderboardError {
    /// This organization has no team with this id, or the team (or the organization) has no leaderboard.
    #[error("leaderboard not found")]
    NotFound,
    #[error("use 1 to 50 characters")]
    InvalidName,
    /// Errors of the organization checks (for example NotAMember from check_organization_membership).
    #[error(transparent)]
    Organization(#[from] OrganizationError),
    /// Errors of the team checks (for example NotFound from require_team_visible).
    #[error(transparent)]
    Team(#[from] TeamError),
    #[error(transparent)]
    Db(sqlx::Error),
}

/// Turns known constraint violations from the leaderboards migrations into specific variants.
/// Every other database error stays Db (a 500).
impl From<sqlx::Error> for LeaderboardError {
    fn from(error: sqlx::Error) -> Self {
        match error.as_database_error().and_then(|error| error.constraint()) {
            Some("leaderboardNameLength") => Self::InvalidName,
            Some(_) | None => Self::Db(error),
        }
    }
}

impl From<LeaderboardError> for AppError {
    fn from(error: LeaderboardError) -> Self {
        match error {
            LeaderboardError::NotFound => Self::NotFound("leaderboard"),
            LeaderboardError::InvalidName => Self::Validation(vec![FieldError::new("name", error.to_string())]),
            // OrganizationError and TeamError already know their HTTP answers.
            LeaderboardError::Organization(error) => error.into(),
            LeaderboardError::Team(error) => error.into(),
            LeaderboardError::Db(error) => Self::internal(error),
        }
    }
}
