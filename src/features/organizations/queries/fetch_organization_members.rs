use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    clock::clock_utils::clock_now,
    database::utils::prefix_search_pattern::prefix_search_pattern,
    features::{
        organizations::{
            helpers::require_organization_permission::require_organization_permission,
            organizations_errors::OrganizationError,
            organizations_types::{
                OrganizationMemberListItem, OrganizationMembersPage, OrganizationMembersSort,
                OrganizationPermission,
            },
        },
        user::user_types::UserId,
    },
};

// The caller reads one page of the organization's members and the total count of the matching members,
// plus whether the organization has pending join requests / open invitations (each only if the caller may manage them).
// `search` keeps only members whose name or email starts with it (upper/lowercase ignored); None or blank means everyone.
// `sort` picks the order (see OrganizationMembersSort).
// NotAMember if the caller is not a member (outsiders can't tell the organization exists),
// InsufficientRole if they are a member without view_members (owners have every permission).
pub async fn fetch_organization_members(
    db: &PgPool,
    caller_id: &UserId,
    organization_id: Uuid,
    search: Option<&str>,
    sort: OrganizationMembersSort,
    limit: i64,
    offset: i64,
) -> Result<OrganizationMembersPage, OrganizationError> {
    // The caller must be a member with the view_members permission. Their role is kept for the two flags at the end.
    let caller_membership = require_organization_permission(db, caller_id, organization_id, OrganizationPermission::ViewMembers).await?;

    // A blank search ("" or only spaces) is no search at all.
    // Otherwise "Og" becomes the LIKE pattern "og%": lowercased, with % and _ escaped so they match themselves.
    let search_pattern = match search {
        Some(search) if !search.trim().is_empty() => Some(prefix_search_pattern(search)),
        Some(_) | None => None,
    };

    // The sort is sent to SQL as one of these words; the ORDER BY below picks its columns from it.
    let sort = match sort {
        OrganizationMembersSort::Name => "name",
        OrganizationMembersSort::Newest => "newest",
        OrganizationMembersSort::Oldest => "oldest",
        OrganizationMembersSort::Role => "role",
    };

    // Reads one page of an organization's members, with each member's profile and role. Changes nothing.
    // Finds the organization's members with the primary key of "organizationMember" (it starts with
    // "organizationId"), then each member's user and role by their primary keys.
    // Search ($4): when not NULL, keeps only members whose lowercased name or email starts with the pattern
    // ("og%" keeps "Ognjen" and "ognjen@..."). Only this organization's members are checked, so no index on
    // "user" is needed (and "user" is Better Auth's table, which we don't change).
    // Order ($5): each CASE line only counts for its own sort word and is NULL (no effect) for the others:
    //   'role'   -> the owner first (NOT TRUE = FALSE sorts before TRUE), then role name A to Z,
    //   'newest' -> join date, newest first,
    //   'oldest' -> join date, oldest first,
    //   always last: name A to Z, then user id, so every member lands on exactly one page and ties never move.
    //   ('name' uses only that last part.)
    // LIMIT $2 OFFSET $3: skips `offset` members and returns at most `limit` (from calculate_offset_pagination).
    // Returns Ok(Vec<OrganizationMemberListItem>): one item { user_id, name, email, image, role_id, role_name,
    // is_owner, joined_at } per member on this page, or an empty Vec past the last page or when nothing matches.
    // Err(sqlx::Error) if the database call fails.
    // `AS "..."` renames each column to the struct's field name so query_as! can match them.
    // `!` tells sqlx the column is never NULL (it can't always prove that across a JOIN). "image" has no `!`:
    // a user may have no image, so it stays Option<String>. `: UserId` decodes the text id into the UserId wrapper.
    let members = match sqlx::query_as!(
        OrganizationMemberListItem,
        r#"
        SELECT
            "user"."id" AS "user_id!: UserId",
            "user"."name" AS "name!",
            "user"."email" AS "email!",
            "user"."image" AS "image",
            "organizationRole"."id" AS "role_id!",
            "organizationRole"."name" AS "role_name!",
            "organizationRole"."isOwner" AS "is_owner!",
            "organizationMember"."createdAt" AS "joined_at!"
        FROM "organizationMember"
        JOIN "user" ON "user"."id" = "organizationMember"."userId"
        JOIN "organizationRole" ON "organizationRole"."id" = "organizationMember"."roleId"
        WHERE "organizationMember"."organizationId" = $1
            AND (
                $4::text IS NULL
                OR lower("user"."name") LIKE $4
                OR lower("user"."email") LIKE $4
            )
        ORDER BY
            CASE WHEN $5 = 'role' THEN NOT "organizationRole"."isOwner" END,
            CASE WHEN $5 = 'role' THEN lower("organizationRole"."name") END,
            CASE WHEN $5 = 'newest' THEN "organizationMember"."createdAt" END DESC,
            CASE WHEN $5 = 'oldest' THEN "organizationMember"."createdAt" END ASC,
            "user"."name",
            "user"."id"
        LIMIT $2 OFFSET $3
        "#,
        organization_id,
        limit,
        offset,
        search_pattern,
        sort
    )
    .fetch_all(db)
    .await
    {
        Ok(members) => members,
        Err(error) => return Err(error.into()),
    };

    // Counts the organization's members that match the same search (every page, not just this one). Changes nothing.
    // Same search rule as the list above ($2 NULL means count everyone); the sort doesn't change the count.
    // Uses the primary key of "organizationMember" (it starts with "organizationId").
    // Returns Ok(number of matching members), 0 if none match or the organization does not exist.
    // Err(sqlx::Error) if the database call fails.
    // `AS "total!"`: COUNT(*) never returns NULL, so the result is i64, not Option<i64>.
    let total = match sqlx::query_scalar!(
        r#"
        SELECT COUNT(*) AS "total!"
        FROM "organizationMember"
        JOIN "user" ON "user"."id" = "organizationMember"."userId"
        WHERE "organizationMember"."organizationId" = $1
            AND (
                $2::text IS NULL
                OR lower("user"."name") LIKE $2
                OR lower("user"."email") LIKE $2
            )
        "#,
        organization_id,
        search_pattern
    )
    .fetch_one(db)
    .await
    {
        Ok(total) => total,
        Err(error) => return Err(error.into()),
    };

    // The flags below use the role the caller already loaded above (no second permission lookup).
    // Without the permission the flag is just false, and its query is never run.
    let can_manage_join_requests = caller_membership.has_permission(OrganizationPermission::ManageJoinRequests);
    let can_invite_members = caller_membership.has_permission(OrganizationPermission::InviteMembers);

    let has_pending_join_requests = if can_manage_join_requests {
        // Checks whether the organization has at least one pending join request (someone asked to join with the
        // join code and nobody accepted or declined it yet). The same filter as fetch_organization_join_requests,
        // so `true` always means that list is not empty. Ignores search, sort and page. Changes nothing.
        // Uses the index "organizationJoinRequestPendingKey" (pending requests of one organization) and stops at the first match.
        // Returns Ok(true) if there is one, Ok(false) if not. Err(sqlx::Error) if the database call fails.
        // `!` tells sqlx EXISTS(...) is never NULL, so the value is `bool`, not `Option<bool>`.
        let has_pending_join_requests = sqlx::query_scalar!(
            r#"
            SELECT EXISTS (
                SELECT 1
                FROM "organizationJoinRequest"
                WHERE "organizationId" = $1
                    AND "status" = 'pending'
            ) AS "has_pending_join_requests!"
            "#,
            organization_id
        )
        .fetch_one(db)
        .await;

        match has_pending_join_requests {
            Ok(has_pending_join_requests) => has_pending_join_requests,
            Err(error) => return Err(error.into()),
        }
    } else {
        false
    };

    let has_pending_invitations = if can_invite_members {
        // Checks whether the organization has at least one invitation still waiting for an answer: not accepted
        // and not expired ("expiresAt" after now, $2). Expired ones don't count, though the pending-invitations
        // list still shows them. Ignores search, sort and page. Changes nothing.
        // Uses the index "organizationInvitationOpenEmailKey" (open invitations of one organization) and stops at the first match.
        // Returns Ok(true) if there is one, Ok(false) if not. Err(sqlx::Error) if the database call fails.
        // `!` tells sqlx EXISTS(...) is never NULL, so the value is `bool`, not `Option<bool>`.
        let has_pending_invitations = sqlx::query_scalar!(
            r#"
            SELECT EXISTS (
                SELECT 1
                FROM "organizationInvitation"
                WHERE "organizationId" = $1
                    AND "acceptedAt" IS NULL
                    AND "expiresAt" > $2
            ) AS "has_pending_invitations!"
            "#,
            organization_id,
            clock_now()
        )
        .fetch_one(db)
        .await;

        match has_pending_invitations {
            Ok(has_pending_invitations) => has_pending_invitations,
            Err(error) => return Err(error.into()),
        }
    } else {
        false
    };

    Ok(OrganizationMembersPage {
        members,
        total,
        has_pending_join_requests,
        has_pending_invitations,
    })
}
