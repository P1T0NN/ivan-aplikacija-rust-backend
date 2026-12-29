use sqlx::PgPool;

use crate::{
    clock::clock_utils::clock_now,
    features::{
        organizations::{
            organizations_errors::OrganizationError,
            organizations_types::{MyOrganizationInvitation, MyOrganizationInvitations},
        },
        user::user_types::UserId,
    },
};

// The caller reads one page of the invitations sent to their email that they can still accept, newest first,
// and the total number of them. Only invitations that are not accepted, not expired, from an organization that is
// not deleted, and that the caller is not already a member of: everything in this list can be accepted,
// except while its organization is locked because it isn't paid for. It stays in the list, and works again after that.
pub async fn fetch_my_organization_invitations(
    db: &PgPool,
    caller_id: &UserId,
    limit: i64,
    offset: i64,
) -> Result<(MyOrganizationInvitations, i64), OrganizationError> {
    let now = clock_now();

    // Reads one page of the invitations sent to the caller's email (ignoring case), each with the organization's name
    // and the inviter's name. Changes nothing. Uses the index "organizationInvitationEmailIdx" (invitations by email).
    // Skips invitations that are accepted, expired ("expiresAt" is now ($2) or earlier), from an archived organization,
    // or from an organization the caller already belongs to.
    // Sorted newest first; two invitations made at the same moment are ordered by id, so every invitation lands on
    // exactly one page and the order never changes between calls.
    // LIMIT $3 OFFSET $4: skips `offset` invitations and returns at most `limit` (from calculate_offset_pagination).
    // Returns Ok(Vec<MyOrganizationInvitation>): one item { id, organization_id, organization_name, inviter_name,
    // created_at, expires_at } per invitation on this page, or an empty Vec past the last page.
    // Err(sqlx::Error) if the database call fails.
    // `!` tells sqlx the column is never NULL (it can't always prove that across a JOIN).
    let invitations = sqlx::query_as!(
        MyOrganizationInvitation,
        r#"
        SELECT
            "organizationInvitation"."id" AS "id!",
            "organization"."id" AS "organization_id!",
            "organization"."name" AS "organization_name!",
            "inviter"."name" AS "inviter_name!",
            "organizationInvitation"."createdAt" AS "created_at!",
            "organizationInvitation"."expiresAt" AS "expires_at!"
        FROM "organizationInvitation"
        JOIN "user" AS "caller" ON "caller"."id" = $1
        JOIN "organization" ON "organization"."id" = "organizationInvitation"."organizationId"
        JOIN "user" AS "inviter" ON "inviter"."id" = "organizationInvitation"."invitedBy"
        WHERE lower("organizationInvitation"."email") = lower("caller"."email")
            AND "organizationInvitation"."acceptedAt" IS NULL
            AND "organizationInvitation"."expiresAt" > $2
            AND "organization"."archivedAt" IS NULL
            AND NOT EXISTS (
                SELECT 1 FROM "organizationMember"
                WHERE "organizationMember"."organizationId" = "organization"."id"
                    AND "organizationMember"."userId" = $1
            )
        ORDER BY "organizationInvitation"."createdAt" DESC, "organizationInvitation"."id" DESC
        LIMIT $3 OFFSET $4
        "#,
        caller_id.0,
        now,
        limit,
        offset
    )
    .fetch_all(db)
    .await?;

    // Counts all invitations the caller would see in this list (every page), with the same filters as above.
    // Changes nothing. Returns Ok(number of invitations), 0 if there are none. Err(sqlx::Error) if the database call fails.
    // `AS "total!"`: COUNT(*) never returns NULL, so the result is i64, not Option<i64>.
    let total = sqlx::query_scalar!(
        r#"
        SELECT COUNT(*) AS "total!"
        FROM "organizationInvitation"
        JOIN "user" AS "caller" ON "caller"."id" = $1
        JOIN "organization" ON "organization"."id" = "organizationInvitation"."organizationId"
        WHERE lower("organizationInvitation"."email") = lower("caller"."email")
            AND "organizationInvitation"."acceptedAt" IS NULL
            AND "organizationInvitation"."expiresAt" > $2
            AND "organization"."archivedAt" IS NULL
            AND NOT EXISTS (
                SELECT 1 FROM "organizationMember"
                WHERE "organizationMember"."organizationId" = "organization"."id"
                    AND "organizationMember"."userId" = $1
            )
        "#,
        caller_id.0,
        now
    )
    .fetch_one(db)
    .await?;

    Ok((invitations, total))
}
