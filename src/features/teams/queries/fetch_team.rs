use sqlx::PgPool;
use uuid::Uuid;

use crate::features::{
    organizations::{
        helpers::check_organization_membership::check_organization_membership,
        organizations_types::OrganizationPermission,
    },
    sales::utils::can_view_team_sales::can_view_team_sales,
    teams::{
        teams_errors::TeamError,
        teams_types::TeamDetails,
        utils::is_team_lead_or_owner::is_team_lead_or_owner,
    },
    user::user_types::UserId,
};

// The caller reads one team: the same fields as one item of the teams list (fetch_organization_teams),
// plus whether the caller may manage it (`can_manage_team`: its lead or the owner)
// leave it (`can_leave_team`: anyone in the team except its lead)
// and open its sales (`can_view_sales`: its lead, or anyone with view_member_sales).
// The caller must be in the team or have the view_all_teams permission (the owner always has it).
// Organization(NotAMember) if the caller is not in the organization (or it is archived),
// NotFound if the team is not in this organization or the caller may not see it, so a hidden team looks like a missing one.
pub async fn fetch_team(
    db: &PgPool,
    caller_id: &UserId,
    organization_id: Uuid,
    team_id: Uuid,
) -> Result<TeamDetails, TeamError> {
    // 1. The caller must be a member of the organization.
    let caller_membership = check_organization_membership(db, caller_id, organization_id).await?;

    // 2. Read the team.
    // Reads one team with its lead's name and picture. Changes nothing.
    // "member_count" counts everyone in the team, the lead included. "is_member" is true if the caller ($3) is in it.
    // Returns Some({ id, name, description, ... }), or None if this organization has no team with this id.
    // Err(sqlx::Error) if the database call fails.
    // `AS "..."` names each field of the returned row.
    // `!` tells sqlx the value is never NULL. "description" and "lead_image" have no `!`: both can be missing.
    // `: UserId` decodes the text id into the UserId wrapper.
    let team = sqlx::query!(
        r#"
        SELECT
            "team"."id" AS "id!",
            "team"."name" AS "name!",
            "team"."description" AS "description",
            "team"."createdAt" AS "created_at!",
            "team"."leadId" AS "lead_id!: UserId",
            "user"."name" AS "lead_name!",
            "user"."image" AS "lead_image",
            (
                SELECT COUNT(*) FROM "teamMember"
                WHERE "teamMember"."teamId" = "team"."id"
            ) AS "member_count!",
            EXISTS (
                SELECT 1 FROM "teamMember"
                WHERE "teamMember"."teamId" = "team"."id" AND "teamMember"."userId" = $3
            ) AS "is_member!"
        FROM "team"
        JOIN "user" ON "user"."id" = "team"."leadId"
        WHERE "team"."id" = $1 AND "team"."organizationId" = $2
        "#,
        team_id,
        organization_id,
        caller_id.0
    )
    .fetch_optional(db)
    .await?;

    let team = match team {
        Some(team) => team,
        None => return Err(TeamError::NotFound),
    };

    // 3. The caller must be in the team or be allowed to see every team.
    let can_view_all_teams = caller_membership.has_permission(OrganizationPermission::ViewAllTeams);
    if !team.is_member && !can_view_all_teams {
        return Err(TeamError::NotFound);
    }

    // 4. Whether the caller may manage the team: the same rule the team actions check.
    let can_manage_team = is_team_lead_or_owner(caller_membership.is_owner, &team.lead_id, caller_id);

    // 5. Whether the caller may leave the team: anyone in it except its lead, the owner included.
    // Only decides what the app shows: leave_team still does its own checks.
    let is_lead = team.lead_id == *caller_id;
    let can_leave_team = team.is_member && !is_lead;

    // 6. Whether the caller may open the team's sales: the same rule fetch_sales_for_team checks.
    let can_view_sales = can_view_team_sales(&caller_membership, &team.lead_id, caller_id);

    Ok(TeamDetails {
        id: team.id,
        name: team.name,
        description: team.description,
        created_at: team.created_at,
        lead_id: team.lead_id,
        lead_name: team.lead_name,
        lead_image: team.lead_image,
        member_count: team.member_count,
        is_member: team.is_member,
        can_manage_team,
        can_leave_team,
        can_view_sales,
    })
}
