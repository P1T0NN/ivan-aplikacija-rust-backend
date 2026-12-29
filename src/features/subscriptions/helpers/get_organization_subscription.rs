use sqlx::PgPool;
use uuid::Uuid;

use crate::features::{
    organizations::organizations_errors::OrganizationError,
    stripe::stripe_types::SubscriptionStatus,
    subscriptions::subscriptions_types::OrganizationSubscription,
};

// Reads what an organization pays for: if it is free, its trial and its Stripe subscription.
// Does not check who is asking: the caller of this function does that.
// NotFound if the organization does not exist.
pub async fn get_organization_subscription(
    db: &PgPool,
    organization_id: Uuid,
) -> Result<OrganizationSubscription, OrganizationError> {
    // Reads the organization's ($1) "isFree" and its row in "organizationSubscription", both by primary key.
    // Changes nothing.
    // LEFT JOIN: an organization without a row there is still returned, with NULL for everything from it (and FALSE for
    // "cancelAtPeriodEnd"). It has no trial and no subscription.
    // "is_owners_trial": is "trialEndsAt" the end of a free trial ("trialEndsAtSource"), and is the user whose trial it is
    // ("trialUserId") its owner right now? FALSE if it had no trial.
    // Returns Some(OrganizationSubscription), or None if there is no such organization.
    // Err(sqlx::Error) if the database call fails.
    // `!` tells sqlx the value is never NULL, `?` that it can be. `: SubscriptionStatus` decodes the Postgres enum.
    let subscription = sqlx::query_as!(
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
        FROM "organization"
        LEFT JOIN "organizationSubscription"
            ON "organizationSubscription"."organizationId" = "organization"."id"
        WHERE "organization"."id" = $1
        "#,
        organization_id
    )
    .fetch_optional(db)
    .await?;

    match subscription {
        Some(subscription) => Ok(subscription),
        None => Err(OrganizationError::NotFound),
    }
}
