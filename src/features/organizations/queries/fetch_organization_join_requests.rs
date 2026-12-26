use sqlx::PgPool;
use uuid::Uuid;

use crate::features::{
    organizations::{
        helpers::require_organization_permission::require_organization_permission,
        organizations_errors::OrganizationError,
        organizations_types::{
            OrganizationJoinRequestListItem, OrganizationJoinRequestListItems, OrganizationPermission,
        },
    },
    user::user_types::UserId,
};

// The caller reads one page of the organization's pending join requests (not accepted or declined yet),
// oldest first so whoever handles them works through them in the order people asked,
// and the total number of pending requests.
// NotAMember if the caller is not a member, InsufficientRole without manage_join_requests.
pub async fn fetch_organization_join_requests(
    db: &PgPool,
    caller_id: &UserId,
    organization_id: Uuid,
    limit: i64,
    offset: i64,
) -> Result<(OrganizationJoinRequestListItems, i64), OrganizationError> {
    // 1. The caller must be a member with the manage_join_requests permission.
    require_organization_permission(db, caller_id, organization_id, OrganizationPermission::ManageJoinRequests).await?;

    // 2. Read the requests.
    // Reads one page of the organization's pending join requests, each with the asking user's name, email and image.
    // Changes nothing. Uses the index "organizationJoinRequestPendingKey" (pending requests of one organization).
    // Sorted oldest first; two requests made at the same moment are ordered by id, so every request lands on
    // exactly one page and the order never changes between calls.
    // LIMIT $2 OFFSET $3: skips `offset` requests and returns at most `limit` (from calculate_offset_pagination).
    // Returns Ok(Vec<OrganizationJoinRequestListItem>): one item { id, user_id, name, email, image, created_at }
    // per request on this page, or an empty Vec past the last page. Err(sqlx::Error) if the database call fails.
    // `AS "..."` renames each column to the struct's field name so query_as! can match them.
    // `!` tells sqlx the column is never NULL (it can't always prove that across a JOIN); "image" can be NULL.
    // `: UserId` decodes the text id into the UserId wrapper.
    let join_requests = sqlx::query_as!(
        OrganizationJoinRequestListItem,
        r#"
        SELECT
            "organizationJoinRequest"."id" AS "id!",
            "organizationJoinRequest"."userId" AS "user_id!: UserId",
            "user"."name" AS "name!",
            "user"."email" AS "email!",
            "user"."image" AS "image",
            "organizationJoinRequest"."createdAt" AS "created_at!"
        FROM "organizationJoinRequest"
        JOIN "user" ON "user"."id" = "organizationJoinRequest"."userId"
        WHERE "organizationJoinRequest"."organizationId" = $1 AND "organizationJoinRequest"."status" = 'pending'
        ORDER BY "organizationJoinRequest"."createdAt" ASC, "organizationJoinRequest"."id" ASC
        LIMIT $2 OFFSET $3
        "#,
        organization_id,
        limit,
        offset
    )
    .fetch_all(db)
    .await?;

    // Counts all pending join requests of the organization (every page, not just this one). Changes nothing.
    // Returns Ok(number of pending requests), 0 if there are none. Err(sqlx::Error) if the database call fails.
    // `AS "total!"`: COUNT(*) never returns NULL, so the result is i64, not Option<i64>.
    let total = sqlx::query_scalar!(
        r#"
        SELECT COUNT(*) AS "total!"
        FROM "organizationJoinRequest"
        WHERE "organizationId" = $1 AND "status" = 'pending'
        "#,
        organization_id
    )
    .fetch_one(db)
    .await?;

    Ok((join_requests, total))
}
