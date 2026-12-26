use sqlx::PgPool;

use crate::features::{
    organizations::{
        organizations_errors::OrganizationError,
        organizations_types::{MyOrganizationJoinRequest, MyOrganizationJoinRequests, OrganizationJoinRequestStatus},
    },
    user::user_types::UserId,
};

// The caller reads one page of their own join requests that are still pending, newest first,
// and the total number of them. Accepted and declined requests (history) and requests to deleted (archived)
// organizations are left out.
pub async fn fetch_my_organization_join_requests(
    db: &PgPool,
    caller_id: &UserId,
    limit: i64,
    offset: i64,
) -> Result<(MyOrganizationJoinRequests, i64), OrganizationError> {
    // Reads one page of the caller's pending join requests, each with the organization's name. Changes nothing.
    // Uses the index "organizationJoinRequestUserIdIdx" (requests of one user). Skips accepted and declined requests
    // and archived organizations.
    // Sorted newest first; two requests made at the same moment are ordered by id, so every request lands on
    // exactly one page and the order never changes between calls.
    // LIMIT $2 OFFSET $3: skips `offset` requests and returns at most `limit` (from calculate_offset_pagination).
    // Returns Ok(Vec<MyOrganizationJoinRequest>): one item { id, organization_id, organization_name, status, created_at,
    // decided_at } per request on this page, or an empty Vec past the last page. Err(sqlx::Error) if the database call fails.
    // `!` tells sqlx the column is never NULL; "decided_at" is NULL while pending.
    // `: OrganizationJoinRequestStatus` decodes the Postgres enum into the Rust enum.
    let join_requests = sqlx::query_as!(
        MyOrganizationJoinRequest,
        r#"
        SELECT
            "organizationJoinRequest"."id" AS "id!",
            "organization"."id" AS "organization_id!",
            "organization"."name" AS "organization_name!",
            "organizationJoinRequest"."status" AS "status!: OrganizationJoinRequestStatus",
            "organizationJoinRequest"."createdAt" AS "created_at!",
            "organizationJoinRequest"."decidedAt" AS "decided_at"
        FROM "organizationJoinRequest"
        JOIN "organization" ON "organization"."id" = "organizationJoinRequest"."organizationId"
        WHERE "organizationJoinRequest"."userId" = $1
            AND "organizationJoinRequest"."status" = 'pending'
            AND "organization"."archivedAt" IS NULL
        ORDER BY "organizationJoinRequest"."createdAt" DESC, "organizationJoinRequest"."id" DESC
        LIMIT $2 OFFSET $3
        "#,
        caller_id.0,
        limit,
        offset
    )
    .fetch_all(db)
    .await?;

    // Counts all the caller's pending join requests to organizations that are not archived (every page),
    // with the same filters as above. Changes nothing.
    // Returns Ok(number of requests), 0 if there are none. Err(sqlx::Error) if the database call fails.
    // `AS "total!"`: COUNT(*) never returns NULL, so the result is i64, not Option<i64>.
    let total = sqlx::query_scalar!(
        r#"
        SELECT COUNT(*) AS "total!"
        FROM "organizationJoinRequest"
        JOIN "organization" ON "organization"."id" = "organizationJoinRequest"."organizationId"
        WHERE "organizationJoinRequest"."userId" = $1
            AND "organizationJoinRequest"."status" = 'pending'
            AND "organization"."archivedAt" IS NULL
        "#,
        caller_id.0
    )
    .fetch_one(db)
    .await?;

    Ok((join_requests, total))
}
