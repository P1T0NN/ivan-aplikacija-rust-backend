use crate::{
    errors::{AppError, FieldError},
    features::organizations::organizations_errors::OrganizationError,
};

#[derive(Debug, thiserror::Error)]
pub enum TeamError {
    /// No team with this id in this organization, or the caller may not see it (they can't tell which).
    #[error("team not found")]
    NotFound,
    /// The user picked as the new lead is not a member of the team.
    #[error("team member not found")]
    MemberNotFound,
    /// Only the organization's owner can create teams. There is no permission for it.
    #[error("only the organization's owner can do this")]
    NotOrganizationOwner,
    /// Only the team's lead or the organization's owner can manage the team (its members, its lead).
    #[error("only the team lead or the organization's owner can do this")]
    NotTeamLeadOrOwner,
    #[error("this user is already in the team")]
    AlreadyTeamMember,
    #[error("a team with this name already exists")]
    NameTaken,
    #[error("use 1 to 50 characters")]
    InvalidName,
    #[error("use at most 100 characters")]
    InvalidDescription,
    /// The user picked as the new lead already leads the team.
    #[error("this user is already the lead of this team")]
    AlreadyLead,
    /// The lead can't leave the team or be removed from it: every team always has a lead.
    #[error("the team lead can't leave the team or be removed from it, transfer the lead to another member first")]
    LeadTransferRequired,
    /// Someone else changed the team's lead or members between the checks and the change, so nothing was changed.
    /// The client can try again.
    #[error("the team changed in the meantime, try again")]
    TeamChanged,
    /// Errors of the organization checks (for example NotAMember from check_organization_membership).
    #[error(transparent)]
    Organization(#[from] OrganizationError),
    #[error(transparent)]
    Db(sqlx::Error),
}

/// Turns known constraint violations from the teams migrations into specific variants.
/// Every other database error stays Db (a 500).
impl From<sqlx::Error> for TeamError {
    fn from(error: sqlx::Error) -> Self {
        match error.as_database_error().and_then(|error| error.constraint()) {
            Some("teamNameKey") => Self::NameTaken,
            Some("teamNameLength") => Self::InvalidName,
            Some("teamDescriptionLength") => Self::InvalidDescription,
            // The new lead left the team, or the member who was leaving became its lead, between the checks and the change.
            Some("teamLeadIdFkey") => Self::TeamChanged,
            Some("teamMemberPkey") => Self::AlreadyTeamMember,
            // The team was deleted between the checks and the insert.
            Some("teamMemberTeamIdFkey") => Self::NotFound,
            // The organization was deleted, or the user left it, between the checks and the insert.
            Some("teamOrganizationIdFkey") | Some("teamCreatorIdFkey") => {
                Self::Organization(OrganizationError::NotAMember)
            }
            // The user being put in the team left the organization between the checks and the insert.
            Some("teamMemberOrganizationMemberFkey") => Self::Organization(OrganizationError::MemberNotFound),
            Some(_) | None => Self::Db(error),
        }
    }
}

impl From<TeamError> for AppError {
    fn from(error: TeamError) -> Self {
        match error {
            TeamError::NotFound => Self::NotFound("team"),
            TeamError::MemberNotFound => Self::NotFound("team member"),
            TeamError::NotOrganizationOwner | TeamError::NotTeamLeadOrOwner => Self::Forbidden,
            TeamError::NameTaken
            | TeamError::AlreadyTeamMember
            | TeamError::AlreadyLead
            | TeamError::LeadTransferRequired
            | TeamError::TeamChanged => {
                Self::Conflict(error.to_string())
            }
            TeamError::InvalidName => Self::Validation(vec![FieldError::new("name", error.to_string())]),
            TeamError::InvalidDescription => {
                Self::Validation(vec![FieldError::new("description", error.to_string())])
            }
            // OrganizationError already knows its HTTP answer.
            TeamError::Organization(error) => error.into(),
            TeamError::Db(error) => Self::internal(error),
        }
    }
}
