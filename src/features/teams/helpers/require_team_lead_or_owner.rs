use sqlx::PgPool;
use uuid::Uuid;

use crate::features::{
    organizations::helpers::check_organization_membership::check_organization_membership,
    teams::{
        helpers::{get_team_lead_id::get_team_lead_id, require_team_visible::require_team_visible},
        teams_errors::TeamError,
        utils::is_team_lead_or_owner::is_team_lead_or_owner,
    },
    user::user_types::UserId,
};

// Lets the caller continue only if they are the team's lead or the organization's owner.
// The owner does not have to be in the team.
// Returns the user id of the team's lead, for callers that need to know who it is.
// Organization(NotAMember) if the caller is not in the organization (or it is archived),
// NotFound if the team is not in this organization or the caller may not see it,
// NotTeamLeadOrOwner if the caller is neither.
pub async fn require_team_lead_or_owner(
    db: &PgPool,
    caller_id: &UserId,
    organization_id: Uuid,
    team_id: Uuid,
) -> Result<UserId, TeamError> {
    // 1. The caller must be a member of the organization (this also hides archived organizations).
    let caller_membership = check_organization_membership(db, caller_id, organization_id).await?;

    // 2. The team must exist in this organization.
    let lead_id = get_team_lead_id(db, organization_id, team_id).await?;

    // 3. The caller must be the team's lead or the organization's owner.
    // If they are neither and may not even see the team, they get NotFound, so they can't tell that it exists.
    if !is_team_lead_or_owner(caller_membership.is_owner, &lead_id, caller_id) {
        require_team_visible(db, caller_id, &caller_membership, team_id).await?;
        return Err(TeamError::NotTeamLeadOrOwner);
    }

    Ok(lead_id)
}
