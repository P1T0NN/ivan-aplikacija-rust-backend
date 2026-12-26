use sqlx::PgPool;
use uuid::Uuid;

use crate::features::{organizations::organizations_errors::OrganizationError, user::user_types::UserId};

// The logged-in user (the caller) declines an invitation from their "my invitations" list.
// The invitation is deleted, so it also disappears from the organization's pending invitations list;
// the organization can invite the same email again later.
// InvitationNotFound if there is no open invitation with this id sent to the caller's email
// (also when it was sent to someone else: the caller can't learn about other people's invitations).
// InvitationAlreadyAccepted if it was already accepted.
pub async fn decline_my_organization_invitation(
    db: &PgPool,
    caller_id: &UserId,
    invitation_id: Uuid,
) -> Result<(), OrganizationError> {
    // Deletes the invitation with this id, but only if it was sent to the caller's email (ignoring case) and is not
    // accepted yet. Changes at most one row.
    // Returns Some(true) if it was deleted now, Some(false) if it is the caller's but already accepted,
    // None if no invitation with this id was sent to the caller. Err(sqlx::Error) if the database call fails.
    // How: "targetInvitation" finds the caller's invitation (whatever its state); "declinedInvitation" deletes it only
    // if still open; the final SELECT reports whether the delete happened.
    let was_declined = sqlx::query_scalar!(
        r#"
        WITH "callerEmail" AS (
            SELECT lower("email") AS "email" FROM "user" WHERE "id" = $2
        ),
        "targetInvitation" AS (
            SELECT "organizationInvitation"."id"
            FROM "organizationInvitation", "callerEmail"
            WHERE "organizationInvitation"."id" = $1
                AND lower("organizationInvitation"."email") = "callerEmail"."email"
        ),
        "declinedInvitation" AS (
            DELETE FROM "organizationInvitation"
            WHERE "id" IN (SELECT "id" FROM "targetInvitation") AND "acceptedAt" IS NULL
            RETURNING "id"
        )
        SELECT EXISTS (SELECT 1 FROM "declinedInvitation") AS "was_declined!"
        FROM "targetInvitation"
        "#,
        invitation_id,
        caller_id.0
    )
    .fetch_optional(db)
    .await?;

    match was_declined {
        Some(true) => Ok(()),
        Some(false) => Err(OrganizationError::InvitationAlreadyAccepted),
        None => Err(OrganizationError::InvitationNotFound),
    }
}
