use sqlx::PgPool;
use uuid::Uuid;

use crate::features::{
    organizations::organizations_types::{OrganizationMembership, OrganizationPermission},
    teams::teams_errors::TeamError,
    user::user_types::UserId,
};

// Lets the caller continue only if they may see the team: they are in it, or they have the view_all_teams
// permission (the owner always has it).
// `caller_membership` is the caller's membership in the team's organization (from check_organization_membership).
// NotFound if they may not see it, so a hidden team looks like a missing one.
// Does not check that the team exists in the organization: get_team_lead_id does that.
pub async fn require_team_visible(
    db: &PgPool,
    caller_id: &UserId,
    caller_membership: &OrganizationMembership,
    team_id: Uuid,
) -> Result<(), TeamError> {
    if caller_membership.has_permission(OrganizationPermission::ViewAllTeams) {
        return Ok(());
    }

    // Checks whether the caller has a row in "teamMember" for this team. Changes nothing.
    // Returns true if they are in the team, false if not. Err(sqlx::Error) if the database call fails.
    // `AS "is_member!"`: EXISTS never returns NULL, so the result is bool, not Option<bool>.
    let is_member = sqlx::query_scalar!(
        r#"
        SELECT EXISTS (
            SELECT 1 FROM "teamMember"
            WHERE "teamId" = $1 AND "userId" = $2
        ) AS "is_member!"
        "#,
        team_id,
        caller_id.0
    )
    .fetch_one(db)
    .await?;

    if !is_member {
        return Err(TeamError::NotFound);
    }

    Ok(())
}
