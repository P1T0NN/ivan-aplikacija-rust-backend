use sqlx::PgPool;
use uuid::Uuid;

use crate::features::{
    organizations::helpers::check_organization_membership::check_organization_membership,
    teams::{
        helpers::{get_team_lead_id::get_team_lead_id, require_team_visible::require_team_visible},
        teams_errors::TeamError,
    },
    user::user_types::UserId,
};

// The caller leaves the team on their own. They stay in the organization and in their other teams.
// Any team member may leave, except the lead.
// Organization(NotAMember) if the caller is not in the organization (or it is archived),
// NotFound if the team is not in this organization or the caller may not see it,
// LeadTransferRequired if the caller is the team's lead: they must hand it to another team member first,
// MemberNotFound if the caller is not in the team but may see it (view_all_teams, or the owner).
pub async fn leave_team(
    db: &PgPool,
    caller_id: &UserId,
    organization_id: Uuid,
    team_id: Uuid,
) -> Result<(), TeamError> {
    // 1. The caller must be a member of the organization, and the team must be in it.
    let caller_membership = check_organization_membership(db, caller_id, organization_id).await?;
    let lead_id = get_team_lead_id(db, organization_id, team_id).await?;

    // 2. The lead can't leave: every team always has a lead.
    let caller_is_lead = lead_id == *caller_id;

    if caller_is_lead {
        return Err(TeamError::LeadTransferRequired);
    }

    // 3. Leave.
    // Deletes the caller's row in "teamMember" for this team, found by its primary key ("teamId", "userId").
    // Changes nothing else. Returns how many rows were deleted: 1 if the caller left, 0 if they are not in the team.
    // Fails with "teamLeadIdFkey" if the caller became the lead after step 1 (TeamError::TeamChanged).
    let leave = sqlx::query!(
        r#"
        DELETE FROM "teamMember"
        WHERE "teamId" = $1 AND "userId" = $2
        "#,
        team_id,
        caller_id.0
    )
    .execute(db)
    .await?;

    if leave.rows_affected() == 0 {
        // They are not in the team. If they may not see it either, they get NotFound, so they can't tell that it exists.
        require_team_visible(db, caller_id, &caller_membership, team_id).await?;
        return Err(TeamError::MemberNotFound);
    }

    Ok(())
}
