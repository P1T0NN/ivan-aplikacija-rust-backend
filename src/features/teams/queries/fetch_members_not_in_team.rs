use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    database::utils::prefix_search_pattern::prefix_search_pattern,
    features::{
        teams::{
            helpers::require_team_lead_or_owner::require_team_lead_or_owner,
            teams_errors::TeamError,
            teams_types::{MemberNotInTeamListItem, MemberNotInTeamListItems},
        },
        user::user_types::UserId,
    },
};

// The caller (the team's lead or the organization's owner) reads one page of the organization's members who are
// not in the team yet, and the total count of them. For picking who to add (add_team_member).
// `search` keeps only members whose name starts with it (upper/lowercase ignored); None or blank means everyone.
// No emails, and the search does not look at them either: seeing emails needs the view_members permission,
// and searching them would let a lead without it guess someone's email.
// Organization(NotAMember) if the caller is not in the organization (or it is archived),
// NotFound if the team is not in this organization or the caller may not see it,
// NotTeamLeadOrOwner if the caller is neither.
pub async fn fetch_members_not_in_team(
    db: &PgPool,
    caller_id: &UserId,
    organization_id: Uuid,
    team_id: Uuid,
    search: Option<&str>,
    limit: i64,
    offset: i64,
) -> Result<(MemberNotInTeamListItems, i64), TeamError> {
    // 1. The caller must be the team's lead or the organization's owner, and the team must be in this organization.
    require_team_lead_or_owner(db, caller_id, organization_id, team_id).await?;

    // A blank search ("" or only spaces) is no search at all.
    // Otherwise "Og" becomes the LIKE pattern "og%": lowercased, with % and _ escaped so they match themselves.
    let search_pattern = match search {
        Some(search) if !search.trim().is_empty() => Some(prefix_search_pattern(search)),
        Some(_) | None => None,
    };

    // 2. Read the members.
    // Reads one page of the organization's members who have no row in "teamMember" for this team ($2),
    // with their name and picture. Changes nothing.
    // Search ($3): when not NULL, keeps only members whose lowercased name starts with the pattern.
    // Sorted by name (A to Z, ignoring case), then user id, so everyone lands on exactly one page.
    // LIMIT $4 OFFSET $5: skips `offset` members and returns at most `limit` (from calculate_offset_pagination).
    // Returns one MemberNotInTeamListItem per member on this page, or an empty Vec past the last page
    // or when nobody matches. Err(sqlx::Error) if the database call fails.
    // `AS "..."` renames each column to the struct's field name so query_as! can match them.
    // `!` tells sqlx the value is never NULL. "image" has no `!`: a user may have no picture.
    // `: UserId` decodes the text id into the UserId wrapper.
    let members = sqlx::query_as!(
        MemberNotInTeamListItem,
        r#"
        SELECT
            "user"."id" AS "user_id!: UserId",
            "user"."name" AS "name!",
            "user"."image" AS "image"
        FROM "organizationMember"
        JOIN "user" ON "user"."id" = "organizationMember"."userId"
        WHERE "organizationMember"."organizationId" = $1
            AND NOT EXISTS (
                SELECT 1 FROM "teamMember"
                WHERE "teamMember"."teamId" = $2 AND "teamMember"."userId" = "organizationMember"."userId"
            )
            AND ($3::text IS NULL OR lower("user"."name") LIKE $3)
        ORDER BY lower("user"."name"), "user"."id"
        LIMIT $4 OFFSET $5
        "#,
        organization_id,
        team_id,
        search_pattern,
        limit,
        offset
    )
    .fetch_all(db)
    .await?;

    // Counts the organization's members who are not in the team and match the same search (every page, not just
    // this one). Changes nothing. Returns the number of them, 0 if nobody matches.
    // Err(sqlx::Error) if the database call fails.
    // `AS "total!"`: COUNT(*) never returns NULL, so the result is i64, not Option<i64>.
    let total = sqlx::query_scalar!(
        r#"
        SELECT COUNT(*) AS "total!"
        FROM "organizationMember"
        JOIN "user" ON "user"."id" = "organizationMember"."userId"
        WHERE "organizationMember"."organizationId" = $1
            AND NOT EXISTS (
                SELECT 1 FROM "teamMember"
                WHERE "teamMember"."teamId" = $2 AND "teamMember"."userId" = "organizationMember"."userId"
            )
            AND ($3::text IS NULL OR lower("user"."name") LIKE $3)
        "#,
        organization_id,
        team_id,
        search_pattern
    )
    .fetch_one(db)
    .await?;

    Ok((members, total))
}
