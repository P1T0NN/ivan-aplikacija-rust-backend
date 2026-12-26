use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    database::utils::prefix_search_pattern::prefix_search_pattern,
    features::{
        organizations::helpers::check_organization_membership::check_organization_membership,
        teams::{
            helpers::{get_team_lead_id::get_team_lead_id, require_team_visible::require_team_visible},
            teams_errors::TeamError,
            teams_types::{TeamMemberListItem, TeamMembersPage},
            utils::is_team_lead_or_owner::is_team_lead_or_owner,
        },
        user::user_types::UserId,
    },
};

// The caller reads one page of the team's members and the total count of them,
// plus whether they may manage the team (they are its lead or the organization's owner).
// The caller must be in the team or have the view_all_teams permission (the owner always has it).
// `search` keeps only members whose name starts with it (upper/lowercase ignored); None or blank means everyone.
// No emails, and the search does not look at them either: seeing emails needs the view_members permission,
// and searching them would let someone without it guess a member's email.
// Organization(NotAMember) if the caller is not in the organization (or it is archived),
// NotFound if the team is not in this organization or the caller may not see it, so a hidden team looks like a missing one.
pub async fn fetch_team_members(
    db: &PgPool,
    caller_id: &UserId,
    organization_id: Uuid,
    team_id: Uuid,
    search: Option<&str>,
    limit: i64,
    offset: i64,
) -> Result<TeamMembersPage, TeamError> {
    // 1. The caller must be a member of the organization, and the team must be in it.
    let caller_membership = check_organization_membership(db, caller_id, organization_id).await?;
    let lead_id = get_team_lead_id(db, organization_id, team_id).await?;

    // 2. The caller must be in the team or be allowed to see every team.
    require_team_visible(db, caller_id, &caller_membership, team_id).await?;

    // A blank search ("" or only spaces) is no search at all.
    // Otherwise "Og" becomes the LIKE pattern "og%": lowercased, with % and _ escaped so they match themselves.
    let search_pattern = match search {
        Some(search) if !search.trim().is_empty() => Some(prefix_search_pattern(search)),
        Some(_) | None => None,
    };

    // 3. Read the members.
    // Reads one page of the team's members with their name and picture. Changes nothing.
    // "is_lead" is true for the team's lead ($2).
    // Search ($3): when not NULL, keeps only members whose lowercased name starts with the pattern, the lead included.
    // Sorted with the lead first, then by name (A to Z, ignoring case),
    // then user id, so members with the same name keep a fixed order and everyone lands on exactly one page.
    // LIMIT $4 OFFSET $5: skips `offset` members and returns at most `limit` (from calculate_offset_pagination).
    // Returns one TeamMemberListItem per member on this page, or an empty Vec past the last page
    // or when nobody matches.
    // Err(sqlx::Error) if the database call fails.
    // `AS "..."` renames each column to the struct's field name so query_as! can match them.
    // `!` tells sqlx the value is never NULL. "image" has no `!`: a user may have no picture.
    // `: UserId` decodes the text id into the UserId wrapper.
    let members = sqlx::query_as!(
        TeamMemberListItem,
        r#"
        SELECT
            "user"."id" AS "user_id!: UserId",
            "user"."name" AS "name!",
            "user"."image" AS "image",
            "teamMember"."userId" = $2 AS "is_lead!",
            "teamMember"."createdAt" AS "joined_at!"
        FROM "teamMember"
        JOIN "user" ON "user"."id" = "teamMember"."userId"
        WHERE "teamMember"."teamId" = $1
            AND ($3::text IS NULL OR lower("user"."name") LIKE $3)
        ORDER BY "teamMember"."userId" = $2 DESC, lower("user"."name"), "user"."id"
        LIMIT $4 OFFSET $5
        "#,
        team_id,
        lead_id.0,
        search_pattern,
        limit,
        offset
    )
    .fetch_all(db)
    .await?;

    // Counts the team's members who match the same search (every page, not just this one), the lead included.
    // Changes nothing. Returns the number of them, 0 if nobody matches. Err(sqlx::Error) if the database call fails.
    // `AS "total!"`: COUNT(*) never returns NULL, so the result is i64, not Option<i64>.
    let total = sqlx::query_scalar!(
        r#"
        SELECT COUNT(*) AS "total!"
        FROM "teamMember"
        JOIN "user" ON "user"."id" = "teamMember"."userId"
        WHERE "teamMember"."teamId" = $1
            AND ($2::text IS NULL OR lower("user"."name") LIKE $2)
        "#,
        team_id,
        search_pattern
    )
    .fetch_one(db)
    .await?;

    // The flag uses the role and the lead already loaded in step 1 (no extra query), so the search does not affect it.
    // It is the same rule that require_team_lead_or_owner checks before the team is changed.
    let can_manage_team = is_team_lead_or_owner(caller_membership.is_owner, &lead_id, caller_id);

    Ok(TeamMembersPage {
        members,
        total,
        can_manage_team,
    })
}
