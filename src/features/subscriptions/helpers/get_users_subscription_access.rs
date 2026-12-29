use std::collections::HashMap;

use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    clock::clock_utils::clock_now,
    features::{
        stripe::stripe_types::SubscriptionStatus,
        subscriptions::{
            subscriptions_types::{OrganizationSubscription, SubscriptionAccess},
            utils::get_subscription_access::get_subscription_access,
        },
        user::user_types::UserId,
    },
};

// Which of a user's organizations are open or locked, by organization id. For lists, so they don't ask one by one.
// Empty while payments are off, and archived organizations are left out: an organization that isn't in it is not locked.
// `payments_enabled` is SUBSCRIPTION_PAYMENTS_ENABLED, passed in so the tests can check both.
pub async fn get_users_subscription_access(
    db: &PgPool,
    user_id: &UserId,
    payments_enabled: bool,
) -> Result<HashMap<Uuid, SubscriptionAccess>, sqlx::Error> {
    if !payments_enabled {
        return Ok(HashMap::new());
    }

    // Reads, for every organization the user ($1) is a member of and that is not archived, its "isFree" and its row in
    // "organizationSubscription". Changes nothing. The same columns as in get_organization_subscription.
    // LEFT JOIN: an organization without a row there is still returned, with NULL for everything from it.
    // "is_owners_trial": is "trialEndsAt" the end of a free trial ("trialEndsAtSource"), and is the user whose trial it is
    // ("trialUserId") its owner right now? FALSE if it had no trial.
    // Returns one OrganizationSubscription per organization, or an empty Vec if the user is in none.
    // Err(sqlx::Error) if the database call fails.
    // `!` tells sqlx the value is never NULL, `?` that it can be. `: SubscriptionStatus` decodes the Postgres enum.
    let subscriptions = sqlx::query_as!(
        OrganizationSubscription,
        r#"
        SELECT
            "organization"."id" AS "organization_id!",
            "organization"."isFree" AS "is_free!",
            "organizationSubscription"."trialEndsAt" AS "trial_ends_at?",
            EXISTS (
                SELECT 1
                FROM "organizationMember" AS "ownerMember"
                JOIN "organizationRole" AS "ownerRole"
                    ON "ownerRole"."id" = "ownerMember"."roleId" AND "ownerRole"."isOwner"
                WHERE "ownerMember"."organizationId" = "organization"."id"
                    AND "ownerMember"."userId" = "organizationSubscription"."trialUserId"
                    AND "organizationSubscription"."trialEndsAtSource" = 'trial'
            ) AS "is_owners_trial!",
            "organizationSubscription"."stripeCustomerId" AS "stripe_customer_id?",
            "organizationSubscription"."stripeSubscriptionId" AS "stripe_subscription_id?",
            "organizationSubscription"."status" AS "status?: SubscriptionStatus",
            "organizationSubscription"."currentPeriodEnd" AS "current_period_end?",
            "organizationSubscription"."pastDueSince" AS "past_due_since?",
            COALESCE("organizationSubscription"."cancelAtPeriodEnd", FALSE) AS "cancel_at_period_end!"
        FROM "organizationMember"
        JOIN "organization" ON "organization"."id" = "organizationMember"."organizationId"
        LEFT JOIN "organizationSubscription"
            ON "organizationSubscription"."organizationId" = "organization"."id"
        WHERE "organizationMember"."userId" = $1 AND "organization"."archivedAt" IS NULL
        "#,
        user_id.0
    )
    .fetch_all(db)
    .await?;

    let now = clock_now();

    Ok(subscriptions
        .iter()
        .map(|subscription| {
            (subscription.organization_id, get_subscription_access(subscription, payments_enabled, now))
        })
        .collect())
}
