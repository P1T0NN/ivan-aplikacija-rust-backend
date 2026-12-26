use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    clock::clock_utils::clock_now,
    features::{
        organizations::{
            helpers::require_organization_permission::require_organization_permission,
            organizations_errors::OrganizationError,
            organizations_types::{
                OrganizationPendingInvitation, OrganizationPendingInvitations, OrganizationPermission,
            },
        },
        user::user_types::UserId,
    },
};

// The caller reads one page of the organization's open invitations (not accepted yet), newest first,
// and the total number of open invitations. Expired ones are included and marked, so the caller can invite again.
// NotAMember if the caller is not a member, InsufficientRole without invite_members
// (whoever may send invitations may see them).
pub async fn fetch_organization_pending_invitations(
    db: &PgPool,
    caller_id: &UserId,
    organization_id: Uuid,
    limit: i64,
    offset: i64,
) -> Result<(OrganizationPendingInvitations, i64), OrganizationError> {
    // 1. The caller must be a member with the invite_members permission.
    require_organization_permission(db, caller_id, organization_id, OrganizationPermission::InviteMembers).await?;

    // 2. Read the invitations.
    let now = clock_now();

    // Reads one page of the organization's open invitations (not accepted yet), each with the inviter's name.
    // Changes nothing. Uses the index "organizationInvitationOpenEmailKey" (open invitations of one organization).
    // Sorted newest first; two invitations made at the same moment are ordered by id, so every invitation lands on
    // exactly one page and the order never changes between calls.
    // `is_expired` is true when "expiresAt" is now ($2) or earlier.
    // LIMIT $3 OFFSET $4: skips `offset` invitations and returns at most `limit` (from calculate_offset_pagination).
    // Returns Ok(Vec<OrganizationPendingInvitation>): one item { id, email, invited_by, inviter_name, created_at,
    // expires_at, is_expired } per invitation on this page, or an empty Vec past the last page.
    // Err(sqlx::Error) if the database call fails.
    // `AS "..."` renames each column to the struct's field name so query_as! can match them.
    // `!` tells sqlx the column is never NULL (it can't always prove that across a JOIN).
    // `: UserId` decodes the text id into the UserId wrapper.
    let invitations = sqlx::query_as!(
        OrganizationPendingInvitation,
        r#"
        SELECT
            "organizationInvitation"."id" AS "id!",
            "organizationInvitation"."email" AS "email!",
            "organizationInvitation"."invitedBy" AS "invited_by!: UserId",
            "user"."name" AS "inviter_name!",
            "organizationInvitation"."createdAt" AS "created_at!",
            "organizationInvitation"."expiresAt" AS "expires_at!",
            ("organizationInvitation"."expiresAt" <= $2) AS "is_expired!"
        FROM "organizationInvitation"
        JOIN "user" ON "user"."id" = "organizationInvitation"."invitedBy"
        WHERE "organizationInvitation"."organizationId" = $1 AND "organizationInvitation"."acceptedAt" IS NULL
        ORDER BY "organizationInvitation"."createdAt" DESC, "organizationInvitation"."id" DESC
        LIMIT $3 OFFSET $4
        "#,
        organization_id,
        now,
        limit,
        offset
    )
    .fetch_all(db)
    .await?;

    // Counts all open invitations of the organization (every page, not just this one). Changes nothing.
    // Returns Ok(number of open invitations), 0 if there are none. Err(sqlx::Error) if the database call fails.
    // `AS "total!"`: COUNT(*) never returns NULL, so the result is i64, not Option<i64>.
    let total = sqlx::query_scalar!(
        r#"
        SELECT COUNT(*) AS "total!"
        FROM "organizationInvitation"
        WHERE "organizationId" = $1 AND "acceptedAt" IS NULL
        "#,
        organization_id
    )
    .fetch_one(db)
    .await?;

    Ok((invitations, total))
}
