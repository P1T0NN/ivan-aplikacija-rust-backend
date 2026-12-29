use sqlx::PgConnection;
use uuid::Uuid;

use crate::{
    clock::clock_utils::clock_now,
    features::{
        jobs::jobs_errors::JobError, organizations::organizations_config::ORGANIZATION_PAYMENT_GRACE_IN_DAYS,
        subscriptions::helpers::enqueue_subscription_sync::enqueue_subscription_sync,
    },
};

// Transferring ownership calls this: the old owner's card, invoices and subscription never go to the new owner.
// The organization forgets its customer in Stripe, so the new owner gets their own when they pay, with their own card.
// The time that is already paid for isn't lost: it is saved as "trialEndsAt", so the organization stays open until then,
// and the new owner's first payment is taken when it ends (create_checkout_session does that for every trial).
// A job then cancels the old owner's subscription in Stripe (sync_organization_subscription).
// Does nothing if nobody ever started paying for the organization: a free trial just goes on.
// `connection` is the transaction that transfers the ownership, so neither is ever saved alone.
// The caller must wake the worker after committing (see enqueue_job_in_transaction).
pub async fn detach_subscription_from_owner(
    connection: &mut PgConnection,
    organization_id: Uuid,
) -> Result<(), JobError> {
    // 1. Save the job first: it needs the customer's id, which is gone after the next step.
    enqueue_subscription_sync(connection, organization_id).await?;

    // 2. Forget the customer and the subscription.
    // Empties every Stripe column of the organization's ($1) row in "organizationSubscription", if it has a customer.
    // "trialEndsAt" becomes the latest of: the trial it had, the end of the month that is paid for, or, if a payment
    // failed, the end of the extra days ($2). GREATEST skips the ones that are NULL. On the right of "=" every column
    // still has its old value. "paidUntil" is the time from the subscription, NULL if none is left.
    // "trialEndsAtSource" says which one won: 'previous_subscription' if "paidUntil" is later than what was there,
    // otherwise it stays what it was.
    // Changes one row, or none if there is no customer. Returns nothing. Err(sqlx::Error) if the database call fails.
    sqlx::query!(
        r#"
        UPDATE "organizationSubscription"
        SET ("trialEndsAt", "trialEndsAtSource") = (
                SELECT
                    GREATEST("trialEndsAt", "paidUntil"),
                    CASE
                        WHEN "paidUntil" > COALESCE("trialEndsAt", '-infinity') THEN 'previous_subscription'
                        ELSE "trialEndsAtSource"
                    END
                FROM (
                    SELECT CASE
                        WHEN "status" IN ('active', 'trialing') THEN "currentPeriodEnd"
                        WHEN "status" = 'past_due' THEN "pastDueSince" + $2::bigint * INTERVAL '1 day'
                    END AS "paidUntil"
                ) AS "subscriptionTime"
            ),
            "stripeCustomerId" = NULL,
            "stripeSubscriptionId" = NULL,
            "status" = NULL,
            "currentPeriodEnd" = NULL,
            "pastDueSince" = NULL,
            "cancelAtPeriodEnd" = FALSE,
            "updatedAt" = $3
        WHERE "organizationId" = $1 AND "stripeCustomerId" IS NOT NULL
        "#,
        organization_id,
        ORGANIZATION_PAYMENT_GRACE_IN_DAYS,
        clock_now()
    )
    .execute(connection)
    .await?;

    Ok(())
}
