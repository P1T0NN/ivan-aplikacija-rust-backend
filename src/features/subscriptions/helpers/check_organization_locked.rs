use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    clock::clock_utils::clock_now,
    features::{
        organizations::organizations_errors::OrganizationError,
        subscriptions::{
            helpers::get_organization_subscription::get_organization_subscription,
            utils::get_subscription_access::get_subscription_access,
        },
    },
};

// Tells whether an organization is locked right now because it isn't paid for. While payments are off nothing is ever
// locked, and the database isn't even asked.
// `payments_enabled` is SUBSCRIPTION_PAYMENTS_ENABLED, passed in so the tests can check both.
// NotFound if the organization does not exist.
pub async fn check_organization_locked(
    db: &PgPool,
    organization_id: Uuid,
    payments_enabled: bool,
) -> Result<bool, OrganizationError> {
    if !payments_enabled {
        return Ok(false);
    }

    let subscription = get_organization_subscription(db, organization_id).await?;
    let access = get_subscription_access(&subscription, payments_enabled, clock_now());

    Ok(access.lock_reason.is_some())
}
