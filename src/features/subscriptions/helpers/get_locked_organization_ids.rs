use sqlx::PgPool;
use uuid::Uuid;

use crate::features::{
    subscriptions::helpers::get_users_subscription_access::get_users_subscription_access, user::user_types::UserId,
};

// The organizations of a user that are locked right now because they aren't paid for. Empty while payments are off.
// `payments_enabled` is SUBSCRIPTION_PAYMENTS_ENABLED, passed in so the tests can check both.
pub async fn get_locked_organization_ids(
    db: &PgPool,
    user_id: &UserId,
    payments_enabled: bool,
) -> Result<Vec<Uuid>, sqlx::Error> {
    let access = get_users_subscription_access(db, user_id, payments_enabled).await?;

    Ok(access
        .into_iter()
        .filter(|(_, access)| access.lock_reason.is_some())
        .map(|(organization_id, _)| organization_id)
        .collect())
}
