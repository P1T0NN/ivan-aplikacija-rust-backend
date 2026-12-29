use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    clock::clock_utils::clock_now,
    features::{
        organizations::organizations_errors::OrganizationError,
        subscriptions::helpers::check_organization_locked::check_organization_locked,
        user::user_types::UserId,
    },
};

// The logged-in user (the caller) accepts one invitation, found by its id. Used by the app's
// "my invitations" list (accept_my_organization_invitation), the only way to accept an invitation.
// They become a member of the organization with its default role, and the invitation is marked accepted.
// InvitationNotFound if no invitation has this id,
// NotFound if its organization is archived (deleted),
// InvitationAlreadyAccepted if it was already used, InvitationExpired if it is too old,
// InvitationEmailMismatch if the caller's email is not the one the invitation was sent to,
// AlreadyMember if the caller is already a member of that organization,
// Locked if the organization isn't paid for: the invitation stays open, so they can accept it once it is.
// `payments_enabled` is SUBSCRIPTION_PAYMENTS_ENABLED, passed in so the tests can check both.
// Returns the organization's id, so the frontend can open it.
pub async fn accept_invitation_by_id(
    db: &PgPool,
    caller_id: &UserId,
    invitation_id: Uuid,
    payments_enabled: bool,
) -> Result<Uuid, OrganizationError> {
    // 1. Find the invitation.
    // Reads the invitation with this id (by its primary key): its id, email, expiry, when it was accepted,
    // and whether its organization is archived (deleted). Changes nothing.
    // Returns Some({ id, organization_id, email, expires_at, accepted_at, is_organization_archived }) if found
    // (accepted_at is None if not accepted yet), None if no invitation has this id.
    // Err(sqlx::Error) if the database call fails.
    let invitation = sqlx::query!(
        r#"
        SELECT
            "organizationInvitation"."id",
            "organizationInvitation"."organizationId" AS "organization_id",
            "organizationInvitation"."email",
            "organizationInvitation"."expiresAt" AS "expires_at",
            "organizationInvitation"."acceptedAt" AS "accepted_at",
            ("organization"."archivedAt" IS NOT NULL) AS "is_organization_archived!"
        FROM "organizationInvitation"
        JOIN "organization" ON "organization"."id" = "organizationInvitation"."organizationId"
        WHERE "organizationInvitation"."id" = $1
        "#,
        invitation_id
    )
    .fetch_optional(db)
    .await?;

    let Some(invitation) = invitation else {
        return Err(OrganizationError::InvitationNotFound);
    };

    // An archived (deleted) organization can't be joined: it answers like a missing organization.
    if invitation.is_organization_archived {
        return Err(OrganizationError::NotFound);
    }

    // 2. It must not be used already, and not expired.
    if invitation.accepted_at.is_some() {
        return Err(OrganizationError::InvitationAlreadyAccepted);
    }

    let now = clock_now();

    if invitation.expires_at <= now {
        return Err(OrganizationError::InvitationExpired);
    }

    // 3. The caller must be the person it was sent to.
    // Reads the caller's email. Changes nothing.
    // Returns the email. Err(sqlx::Error) if the database call fails (the caller is logged in, so the user exists).
    let caller_email = sqlx::query_scalar!(
        r#"
        SELECT "email"
        FROM "user"
        WHERE "id" = $1
        "#,
        caller_id.0
    )
    .fetch_one(db)
    .await?;

    let is_invited_email = caller_email.to_lowercase() == invitation.email.to_lowercase();
    if !is_invited_email {
        return Err(OrganizationError::InvitationEmailMismatch);
    }

    // 4. The organization must not be locked. Checked after the email, so only the invited person finds out.
    let is_locked = check_organization_locked(db, invitation.organization_id, payments_enabled).await?;

    if is_locked {
        return Err(OrganizationError::Locked);
    }

    // 5. Join the organization and mark the invitation accepted.
    // In one statement:
    // 1. "acceptedInvitation": sets the invitation's "acceptedAt" to now, but only if it is still not accepted and not
    //    expired (steps 1 and 2 checked that, this repeats it in case another request accepted it in the meantime).
    //    Returns the invitation's organization.
    // 2. inserts one row into "organizationMember": the caller joins that organization with its default role
    //    (the role with "isDefault"), joined now.
    // One statement is all-or-nothing: if the insert fails, the invitation is not marked accepted either.
    // Returns Some(organization id) if the caller joined, None if the invitation was accepted or expired meanwhile.
    // Fails with "organizationMemberPkey" if the caller is already a member (OrganizationError::AlreadyMember).
    let joined_organization_id = sqlx::query_scalar!(
        r#"
        WITH "acceptedInvitation" AS (
            UPDATE "organizationInvitation"
            SET "acceptedAt" = $3
            WHERE "id" = $1 AND "acceptedAt" IS NULL AND "expiresAt" > $3
            RETURNING "organizationId"
        )
        INSERT INTO "organizationMember" ("organizationId", "userId", "roleId", "createdAt")
        SELECT "acceptedInvitation"."organizationId", $2, "organizationRole"."id", $3
        FROM "acceptedInvitation"
        JOIN "organizationRole"
            ON "organizationRole"."organizationId" = "acceptedInvitation"."organizationId"
            AND "organizationRole"."isDefault"
        RETURNING "organizationId"
        "#,
        invitation.id,
        caller_id.0,
        now
    )
    .fetch_optional(db)
    .await?;

    // Nothing joined: another request accepted this invitation in the meantime (or it expired right now).
    let Some(organization_id) = joined_organization_id else {
        return Err(OrganizationError::InvitationAlreadyAccepted);
    };

    Ok(organization_id)
}
