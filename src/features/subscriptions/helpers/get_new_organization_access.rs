use sqlx::PgPool;

use crate::features::{subscriptions::subscriptions_types::NewOrganizationAccess, user::user_types::UserId};

// What the next organization the user creates would get: free, their free trial, or locked until they pay.
// Only a preview, so the app can say it before they create one. create_organization decides, by the same rule: one trial
// per user, also if that organization was archived or has a new owner since then.
// `payments_enabled` is SUBSCRIPTION_PAYMENTS_ENABLED, passed in so the tests can check both.
pub async fn get_new_organization_access(
    db: &PgPool,
    user_id: &UserId,
    payments_enabled: bool,
) -> Result<NewOrganizationAccess, sqlx::Error> {
    if !payments_enabled {
        return Ok(NewOrganizationAccess::Free);
    }

    // Checks whether any organization used the user's ($1) free trial. Changes nothing.
    // Uses the unique index "organizationSubscriptionTrialUserIdKey", the same one that stops a second trial in
    // create_organization.
    // Returns true if one did, false if the user still has their trial. Err(sqlx::Error) if the database call fails.
    // `!` tells sqlx EXISTS(...) is never NULL, so the value is `bool`, not `Option<bool>`. a
    let used_trial = sqlx::query_scalar!(
        r#"
        SELECT EXISTS (
            SELECT 1 FROM "organizationSubscription" WHERE "trialUserId" = $1
        ) AS "used_trial!"
        "#,
        user_id.0
    )
    .fetch_one(db)
    .await?;

    Ok(if used_trial { NewOrganizationAccess::NeedsPayment } else { NewOrganizationAccess::Trial })
}
