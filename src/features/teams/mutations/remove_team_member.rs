use sqlx::PgPool;
use uuid::Uuid;

use crate::features::{
    teams::{helpers::require_team_lead_or_owner::require_team_lead_or_owner, teams_errors::TeamError},
    user::user_types::UserId,
};

// The caller (the team's lead or the organization's owner) removes one member (the target) from the team.
// The target stays in the organization and in their other teams.
// Organization(NotAMember) if the caller is not in the organization (or it is archived),
// NotFound if the team is not in this organization or the caller may not see it,
// NotTeamLeadOrOwner if the caller is neither,
// LeadTransferRequired if the target is the team's lead (the team needs a new lead first),
// MemberNotFound if the target is not in the team.
pub async fn remove_team_member(
    db: &PgPool,
    caller_id: &UserId,
    organization_id: Uuid,
    team_id: Uuid,
    target_user_id: &UserId,
) -> Result<(), TeamError> {
    // 1. The caller must be the team's lead or the organization's owner, and the team must be in this organization.
    let lead_id = require_team_lead_or_owner(db, caller_id, organization_id, team_id).await?;

    // 2. The lead can't be removed, not even by the owner: every team always has a lead.
    let target_is_lead = lead_id == *target_user_id;

    if target_is_lead {
        return Err(TeamError::LeadTransferRequired);
    }

    // 3. Remove the member.
    // Deletes the target's row in "teamMember" for this team, found by its primary key ("teamId", "userId").
    // Changes nothing else. Returns how many rows were deleted: 1 if removed, 0 if the target is not in the team.
    // Fails with "teamLeadIdFkey" if the target became the lead after step 1 (TeamError::TeamChanged).
    let remove_member = sqlx::query!(
        r#"
        DELETE FROM "teamMember"
        WHERE "teamId" = $1 AND "userId" = $2
        "#,
        team_id,
        target_user_id.0
    )
    .execute(db)
    .await?;

    if remove_member.rows_affected() == 0 {
        return Err(TeamError::MemberNotFound);
    }

    Ok(())
}
