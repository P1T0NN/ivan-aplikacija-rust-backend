use sqlx::PgPool;
use uuid::Uuid;

use crate::features::{
    organizations::{
        helpers::check_organization_membership_even_if_locked::check_organization_membership_even_if_locked,
        organizations_config::SUBSCRIPTION_PAYMENTS_ENABLED, organizations_errors::OrganizationError,
        organizations_types::OrganizationMembership,
    },
    subscriptions::helpers::check_organization_locked::check_organization_locked,
    user::user_types::UserId,
};

// The check almost every endpoint of an organization starts with: the user must be a member, and the organization must
// not be locked because it isn't paid for. Returns their role and permissions.
// This is what locks an organization, for reading and for changing, its owner included. The few things that must still
// work while it is locked (paying, archiving, leaving) use check_organization_membership_even_if_locked instead.
// NotAMember if the user is not a member (or the organization is archived), Locked if it is locked.
// The membership is checked first, so an outsider never finds out that a locked organization exists.
pub async fn check_organization_membership(
    db: &PgPool,
    user_id: &UserId,
    organization_id: Uuid,
) -> Result<OrganizationMembership, OrganizationError> {
    let membership = check_organization_membership_even_if_locked(db, user_id, organization_id).await?;

    let is_locked = check_organization_locked(db, organization_id, SUBSCRIPTION_PAYMENTS_ENABLED).await?;

    if is_locked {
        return Err(OrganizationError::Locked);
    }

    Ok(membership)
}
