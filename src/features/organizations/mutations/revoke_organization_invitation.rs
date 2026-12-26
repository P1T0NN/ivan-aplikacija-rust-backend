use sqlx::PgPool;
use uuid::Uuid;

use crate::features::{
    organizations::{
        helpers::require_organization_permission::require_organization_permission,
        organizations_errors::OrganizationError,
        organizations_types::OrganizationPermission,
    },
    user::user_types::UserId,
};

// The caller cancels a pending invitation of the organization (for example one sent to the wrong email).
// The invitation is deleted, so the invited user can no longer accept it.
// NotAMember if the caller is not a member, InsufficientRole without invite_members,
// InvitationNotFound if this organization has no invitation with this id,
// InvitationAlreadyAccepted if it was already accepted (the person is a member now: remove them instead).
pub async fn revoke_organization_invitation(
    db: &PgPool,
    caller_id: &UserId,
    organization_id: Uuid,
    invitation_id: Uuid,
) -> Result<(), OrganizationError> {
    // 1. The caller must be a member with the invite_members permission (whoever may invite may also cancel).
    require_organization_permission(db, caller_id, organization_id, OrganizationPermission::InviteMembers).await?;

    // 2. Delete the invitation.
    // Deletes the invitation with this id, but only if it belongs to this organization and is not accepted yet.
    // Changes at most one row.
    // Returns Some(true) if it was deleted now, Some(false) if it exists but was already accepted,
    // None if this organization has no invitation with this id. Err(sqlx::Error) if the database call fails.
    // How: "targetInvitation" finds the invitation (whatever its state); "revokedInvitation" deletes it only if still
    // open; the final SELECT reports whether the delete happened.
    let was_revoked = sqlx::query_scalar!(
        r#"
        WITH "targetInvitation" AS (
            SELECT "id"
            FROM "organizationInvitation"
            WHERE "id" = $1 AND "organizationId" = $2
        ),
        "revokedInvitation" AS (
            DELETE FROM "organizationInvitation"
            WHERE "id" = $1 AND "organizationId" = $2 AND "acceptedAt" IS NULL
            RETURNING "id"
        )
        SELECT EXISTS (SELECT 1 FROM "revokedInvitation") AS "was_revoked!"
        FROM "targetInvitation"
        "#,
        invitation_id,
        organization_id
    )
    .fetch_optional(db)
    .await?;

    match was_revoked {
        Some(true) => Ok(()),
        Some(false) => Err(OrganizationError::InvitationAlreadyAccepted),
        None => Err(OrganizationError::InvitationNotFound),
    }
}
