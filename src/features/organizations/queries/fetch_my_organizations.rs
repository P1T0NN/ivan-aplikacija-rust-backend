use sqlx::PgPool;

use crate::{
    clock::clock_utils::clock_now,
    features::{
        organizations::{
            organizations_config::ORGANIZATION_RESTORE_WINDOW_IN_DAYS,
            organizations_errors::OrganizationError,
            organizations_types::{MyOrganization, MyOrganizationsPage},
        },
        subscriptions::helpers::{
            get_new_organization_access::get_new_organization_access,
            get_users_subscription_access::get_users_subscription_access,
        },
        user::user_types::UserId,
    },
};

// Reads one page of the user's organizations, the total number of them (every page), whether the user has
// at least one pending join request (asked to join with a code, nobody accepted or declined it yet), whether
// they have at least one invitation they can accept, and what the next organization they create would get.
// Locked organizations (not paid for) are listed too, so the owner can pay and the others know what is going on.
// `limit` and `offset` come from calculate_offset_pagination in the endpoint.
// `payments_enabled` is SUBSCRIPTION_PAYMENTS_ENABLED, passed in so the tests can check both.
pub async fn fetch_my_organizations(
    db: &PgPool,
    user_id: UserId,
    limit: i64,
    offset: i64,
    payments_enabled: bool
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
    // "owner_name" is the name of the member with the owner role.
    // Returns Ok(Vec<row>): one { id, name, slug, created_at, role_id, role_name, is_owner,
    // archived_at, deletes_at, owner_name } per listed membership on this page, or an empty Vec past the last page.
    // Err(sqlx::Error) if the database call fails.
    // The `AS "..."` aliases rename the columns to snake_case field names.
    // The `!` tells sqlx the column is never NULL (sqlx can't always prove that by itself across a JOIN);
    // the `?` tells it the column can be NULL, so the field is an Option.
    let organizations = sqlx::query!(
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
            ("organization"."archivedAt" + make_interval(days => $2)) AS "deletes_at?",
            (
                SELECT "user"."name"
                FROM "organizationMember" AS "ownerMember"
                JOIN "organizationRole" AS "ownerRole"
                    ON "ownerRole"."id" = "ownerMember"."roleId" AND "ownerRole"."isOwner"
                JOIN "user" ON "user"."id" = "ownerMember"."userId"
                WHERE "ownerMember"."organizationId" = "organization"."id"
                LIMIT 1
            ) AS "owner_name?"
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

    // Adds whether each one is open or locked. Why and when is only for its owner.
    let access_by_organization = get_users_subscription_access(db, &user_id, payments_enabled).await?;

    let organizations = organizations
        .into_iter()
        .map(|organization| {
            // None: payments are off, or it is archived. Then it is not locked.
            let access = access_by_organization.get(&organization.id);
            let owner_access = access.filter(|_| organization.is_owner);

            MyOrganization {
                is_locked: access.is_some_and(|access| access.lock_reason.is_some()),
                lock_reason: owner_access.and_then(|access| access.lock_reason),
                locks_at: owner_access.and_then(|access| access.locks_at),
                locks_at_reason: owner_access.and_then(|access| access.locks_at_reason),
                id: organization.id,
                name: organization.name,
                slug: organization.slug,
                created_at: organization.created_at,
                role_id: organization.role_id,
                role_name: organization.role_name,
                is_owner: organization.is_owner,
                archived_at: organization.archived_at,
                deletes_at: organization.deletes_at,
                owner_name: organization.owner_name,
            }
        })
        .collect();

    let new_organization_access = get_new_organization_access(db, &user_id, payments_enabled).await?;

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
            has_pending_invitation,
            new_organization_access
        }),
        Err(error) => Err(error.into())
    }
}
