use sqlx::PgPool;

use crate::{clock::clock_utils::clock_now, features::{organizations::{organizations_config::ORGANIZATION_RESTORE_WINDOW_IN_DAYS, organizations_errors::OrganizationError, organizations_types::{MyOrganization, MyOrganizationsPage}}, user::user_types::UserId}};

// Reads one page of the user's organizations, the total number of them (every page), whether the user has
// at least one pending join request (asked to join with a code, nobody accepted or declined it yet), and whether
// they have at least one invitation they can accept.
// `limit` and `offset` come from calculate_offset_pagination in the endpoint.
pub async fn fetch_my_organizations(
    db: &PgPool,
    user_id: UserId,
    limit: i64,
    offset: i64
) -> Result<MyOrganizationsPage, OrganizationError> {
    // Reads one page of the organizations the user is a member of, with the user's role in each. Changes nothing.
    // Finds the user's memberships with the "organizationMemberUserIdIdx" index, then each organization and the
    // user's role in it by their primary keys.
    // Sorted by organization name (A to Z); two organizations with the same name are ordered by id, so every
    // organization lands on exactly one page and the order never changes between calls.
    // Archived (deleted) organizations are listed only for their owner, so the owner can restore them;
    // other members don't see them at all. For those, "archived_at" is when it was archived and "deletes_at" is
    // that time plus the restore window ($2 days), when the daily cron deletes it. Both are NULL for active ones.
    // LIMIT $3 OFFSET $4: skips `offset` organizations and returns at most `limit`.
    // Returns Ok(Vec<MyOrganization>): one MyOrganization { id, name, slug, created_at, role_id, role_name, is_owner,
    // archived_at, deletes_at } per listed membership on this page, or an empty Vec past the last page.
    // Err(sqlx::Error) if the database call fails.
    // The `AS "..."` aliases rename the columns to the struct's field names so query_as! can match them.
    // The `!` tells sqlx the column is never NULL (sqlx can't always prove that by itself across a JOIN);
    // the `?` tells it the column can be NULL, so the field is an Option.
    let organizations = sqlx::query_as!(
        MyOrganization,
        r#"
        SELECT
            "organization"."id" AS "id!",
            "organization"."name" AS "name!",
            "organization"."slug" AS "slug!",
            "organization"."createdAt" AS "created_at!",
            "organizationRole"."id" AS "role_id!",
            "organizationRole"."name" AS "role_name!",
            "organizationRole"."isOwner" AS "is_owner!",
            "organization"."archivedAt" AS "archived_at?",
            ("organization"."archivedAt" + make_interval(days => $2)) AS "deletes_at?"
        FROM "organizationMember"
        JOIN "organization" ON "organization"."id" = "organizationMember"."organizationId"
        JOIN "organizationRole" ON "organizationRole"."id" = "organizationMember"."roleId"
        WHERE "organizationMember"."userId" = $1
            AND ("organization"."archivedAt" IS NULL OR "organizationRole"."isOwner")
        ORDER BY "organization"."name", "organization"."id"
        LIMIT $3 OFFSET $4
        "#,
        user_id.0.as_str(),
        ORGANIZATION_RESTORE_WINDOW_IN_DAYS,
        limit,
        offset
    )
    .fetch_all(db)
    .await;

    let organizations = match organizations {
        Ok(organizations) => organizations,
        Err(error) => return Err(error.into())
    };

    // Counts all organizations the user would see in this list (every page, not just this one), with the same
    // filter as above: archived ones only where the user is the owner. Changes nothing.
    // Returns Ok(number of organizations), 0 if there are none. Err(sqlx::Error) if the database call fails.
    // `AS "total!"`: COUNT(*) never returns NULL, so the result is i64, not Option<i64>.
    let total = sqlx::query_scalar!(
        r#"
        SELECT COUNT(*) AS "total!"
        FROM "organizationMember"
        JOIN "organization" ON "organization"."id" = "organizationMember"."organizationId"
        JOIN "organizationRole" ON "organizationRole"."id" = "organizationMember"."roleId"
        WHERE "organizationMember"."userId" = $1
            AND ("organization"."archivedAt" IS NULL OR "organizationRole"."isOwner")
        "#,
        user_id.0.as_str()
    )
    .fetch_one(db)
    .await;

    let total = match total {
        Ok(total) => total,
        Err(error) => return Err(error.into())
    };

    // Checks whether the user has at least one pending join request, to an organization that is not archived
    // (requests to deleted organizations can't be answered, so they don't count). Changes nothing.
    // Uses the index "organizationJoinRequestUserIdIdx" (requests of one user) and stops at the first match.
    // Returns Ok(true) if there is one, Ok(false) if not. Err(sqlx::Error) if the database call fails.
    // `!` tells sqlx EXISTS(...) is never NULL, so the value is `bool`, not `Option<bool>`.
    let has_pending_join_request = sqlx::query_scalar!(
        r#"
        SELECT EXISTS (
            SELECT 1
            FROM "organizationJoinRequest"
            JOIN "organization" ON "organization"."id" = "organizationJoinRequest"."organizationId"
            WHERE "organizationJoinRequest"."userId" = $1
                AND "organizationJoinRequest"."status" = 'pending'
                AND "organization"."archivedAt" IS NULL
        ) AS "has_pending_join_request!"
        "#,
        user_id.0.as_str()
    )
    .fetch_one(db)
    .await;

    let has_pending_join_request = match has_pending_join_request {
        Ok(has_pending_join_request) => has_pending_join_request,
        Err(error) => return Err(error.into())
    };

    // Checks whether the user has at least one invitation they can accept right now: sent to their email
    // (ignoring case), not accepted, not expired ("expiresAt" after now, $2), from an organization that is not archived,
    // and not from an organization they already belong to. The same rules as the GET /me/invitations list, so
    // `true` always means that list is not empty. Changes nothing. Stops at the first match.
    // Returns Ok(true) if there is one, Ok(false) if not. Err(sqlx::Error) if the database call fails.
    // `!` tells sqlx EXISTS(...) is never NULL, so the value is `bool`, not `Option<bool>`.
    let has_pending_invitation = sqlx::query_scalar!(
        r#"
        SELECT EXISTS (
            SELECT 1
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
        ) AS "has_pending_invitation!"
        "#,
        user_id.0.as_str(),
        clock_now()
    )
    .fetch_one(db)
    .await;

    match has_pending_invitation {
        Ok(has_pending_invitation) => Ok(MyOrganizationsPage {
            organizations,
            total,
            has_pending_join_request,
            has_pending_invitation
        }),
        Err(error) => Err(error.into())
    }
}
