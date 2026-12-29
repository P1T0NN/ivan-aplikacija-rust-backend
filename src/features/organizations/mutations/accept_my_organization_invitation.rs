use sqlx::PgPool;
use uuid::Uuid;

use crate::features::{
    organizations::{
        helpers::accept_invitation_by_id::accept_invitation_by_id,
        organizations_config::SUBSCRIPTION_PAYMENTS_ENABLED, organizations_errors::OrganizationError,
    },
    user::user_types::UserId,
};

// The logged-in user (the caller) accepts an invitation from their "my invitations" list in the app, by its id.
// The rules are all in accept_invitation_by_id: the caller's email must be the
// invited one, and the invitation must be open, not expired, and its organization not deleted or locked.
// Returns the organization's id, so the frontend can open it.
pub async fn accept_my_organization_invitation(
    db: &PgPool,
    caller_id: &UserId,
    invitation_id: Uuid,
) -> Result<Uuid, OrganizationError> {
    accept_invitation_by_id(db, caller_id, invitation_id, SUBSCRIPTION_PAYMENTS_ENABLED).await
}
