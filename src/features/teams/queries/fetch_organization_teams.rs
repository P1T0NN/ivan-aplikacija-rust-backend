use sqlx::PgPool;
use uuid::Uuid;

use crate::features::{
    organizations::{
        helpers::check_organization_membership::check_organization_membership,
        organizations_types::OrganizationPermission,
    },
    teams::{
        teams_errors::TeamError,
        teams_types::{TeamListItem, TeamListItems},
    },
    user::user_types::UserId,
};

// The caller reads one page of the organization's teams they may see, and the total count of those teams.
// With the view_all_teams permission (the owner always has it) that is every team, without it only the teams they are in.
// Organization(NotAMember) if the caller is not in the organization (or it is archived).
pub async fn fetch_organization_teams(
    db: &PgPool,
    caller_id: &UserId,
    organization_id: Uuid,
    limit: i64,
    offset: i64,
) -> Result<(TeamListItems, i64), TeamError> {
    // 1. The caller must be a member of the organization. Their role decides which teams they see.
    let caller_membership = check_organization_membership(db, caller_id, organization_id).await?;
    let can_view_all_teams = caller_membership.has_permission(OrganizationPermission::ViewAllTeams);

    // 2. Read the teams.
    // Reads one page of the organization's teams, each with its lead's name and picture. Changes nothing.
    // "member_count" counts everyone in the team, the lead included. "is_member" is true if the caller ($2) is in it.
    // Keeps every team if can_view_all_teams ($3) is true, otherwise only the teams the caller is in.
    // Sorted by name (A to Z, ignoring case). Two teams can't have the same name in one organization, but "id" is
    // added at the end anyway, so every team lands on exactly one page.
    // LIMIT $4 OFFSET $5: skips `offset` teams and returns at most `limit` (from calculate_offset_pagination).
    // Returns one TeamListItem per team on this page, or an empty Vec past the last page or if there are none to see.
    // Err(sqlx::Error) if the database call fails.
    // `AS "..."` renames each column to the struct's field name so query_as! can match them.
    // `!` tells sqlx the value is never NULL. "description" and "lead_image" have no `!`: both can be missing.
    // `: UserId` decodes the text id into the UserId wrapper.
    let teams = sqlx::query_as!(
        TeamListItem,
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
                WHERE "teamMember"."teamId" = "team"."id" AND "teamMember"."userId" = $2
            ) AS "is_member!"
        FROM "team"
        JOIN "user" ON "user"."id" = "team"."leadId"
        WHERE "team"."organizationId" = $1
            AND ($3 OR EXISTS (
                SELECT 1 FROM "teamMember"
                WHERE "teamMember"."teamId" = "team"."id" AND "teamMember"."userId" = $2
            ))
        ORDER BY lower("team"."name"), "team"."id"
        LIMIT $4 OFFSET $5
        "#,
        organization_id,
        caller_id.0,
        can_view_all_teams,
        limit,
        offset
    )
    .fetch_all(db)
    .await?;

    // Counts the teams the caller may see, with the same filter as above (every page, not just this one). Changes nothing.
    // Returns the number of teams, 0 if there are none. Err(sqlx::Error) if the database call fails.
    // `AS "total!"`: COUNT(*) never returns NULL, so the result is i64, not Option<i64>.
    let total = sqlx::query_scalar!(
        r#"
        SELECT COUNT(*) AS "total!"
        FROM "team"
        WHERE "team"."organizationId" = $1
            AND ($3 OR EXISTS (
                SELECT 1 FROM "teamMember"
                WHERE "teamMember"."teamId" = "team"."id" AND "teamMember"."userId" = $2
            ))
        "#,
        organization_id,
        caller_id.0,
        can_view_all_teams
    )
    .fetch_one(db)
    .await?;

    Ok((teams, total))
}
