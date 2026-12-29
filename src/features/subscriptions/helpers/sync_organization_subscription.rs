use sqlx::PgConnection;

use crate::{
    clock::clock_utils::clock_now,
    features::{
        stripe::{
            stripe_client::StripeClient,
            stripe_types::{StripeList, StripeSubscription, SubscriptionStatus},
        },
        subscriptions::{
            helpers::match_subscription_to_archive::match_subscription_to_archive,
            subscriptions_errors::SubscriptionError, subscriptions_types::SyncOrganizationSubscriptionJob,
        },
    },
};

// The "sync_organization_subscription" job, run by dispatch_job: makes our row the same as what Stripe has right now.
// The only place that saves what Stripe says about a subscription. Runs when Stripe tells us that something changed, and
// when an organization is archived or restored: then it first stops or resumes the payments in Stripe
// (match_subscription_to_archive).
// Also runs when the ownership is transferred. Then the job's customer is no longer the organization's: it belongs to the
// previous owner, so its subscription is stopped, and only the time that is already paid for is kept.
// It always looks at the current state, of Stripe and of the organization, so it can run twice, late or in the wrong order
// without harm.
// If nobody ever paid, it returns Ok(()) quietly.
// On an error (Stripe or the database) nothing is saved, and the job runs again later.
// `connection` is the job's transaction: the worker commits it together with marking the job as done.
pub async fn sync_organization_subscription(
    connection: &mut PgConnection,
    stripe: &StripeClient,
    job: &SyncOrganizationSubscriptionJob,
) -> Result<(), SubscriptionError> {
    // 1. Lock the organization's row BEFORE asking Stripe. If two of these jobs run for one organization, the second waits
    // here and asks Stripe after the first is done, so an older answer can never overwrite a newer one.
    // Reads the organization's ($1) row in "organizationSubscription". Changes nothing, but FOR UPDATE makes other changes
    // to this row wait until the job's transaction ends.
    // Returns the id of its customer in Stripe: Some(Some(id)), Some(None) if it has no customer, or None if it has no row.
    // Err(sqlx::Error) if the database call fails.
    let organization_customer_id = sqlx::query_scalar!(
        r#"
        SELECT "stripeCustomerId"
        FROM "organizationSubscription"
        WHERE "organizationId" = $1
        FOR UPDATE
        "#,
        job.organization_id
    )
    .fetch_optional(&mut *connection)
    .await?;

    // False after a transfer: the job is about the customer of a previous owner.
    let is_current_customer = organization_customer_id.flatten().as_ref() == Some(&job.stripe_customer_id);

    // 2. Is the organization archived (deleted by its owner)? Its own query, after the lock: read together with it, this
    // could still be the answer from before the wait.
    // Reads whether the organization ($1) is archived. Changes nothing.
    // Returns Some(true) or Some(false), or None if it no longer exists. Err(sqlx::Error) if the database call fails.
    let is_archived = sqlx::query_scalar!(
        r#"SELECT ("archivedAt" IS NOT NULL) AS "is_archived!" FROM "organization" WHERE "id" = $1"#,
        job.organization_id
    )
    .fetch_optional(&mut *connection)
    .await?;

    // Deleted for good is the same as archived here: nobody should keep paying for it.
    let is_archived = is_archived.unwrap_or(true);

    // 3. Ask Stripe for all its subscriptions. "all" includes the cancelled ones, which Stripe normally leaves out.
    let customer_id = job.stripe_customer_id.as_str();
    let subscriptions: StripeList<StripeSubscription> =
        stripe.get("/v1/subscriptions", &[("customer", customer_id), ("status", "all"), ("limit", "100")]).await?;

    // Someone who cancelled and paid again later has an old and a new one. The running one counts, otherwise the newest.
    let current = subscriptions
        .data
        .into_iter()
        .max_by_key(|subscription| (subscription.status.is_running(), subscription.created));

    let Some(subscription) = current else {
        return Ok(());
    };

    // 4. Stop its payments if the organization is archived or has a new owner, or turn them back on if it was restored.
    let must_stop = is_archived || !is_current_customer;
    let subscription = match_subscription_to_archive(stripe, subscription, must_stop).await?;

    if !is_current_customer {
        // Usually detach_subscription_from_owner already saved this time. But if the previous owner paid just before the
        // transfer, our database didn't know about it yet, and Stripe does.
        let is_paid = matches!(subscription.status, SubscriptionStatus::Active | SubscriptionStatus::Trialing);

        if is_paid {
            // Moves the organization's ($1) "trialEndsAt" to the end of the paid month ($2), never to an earlier time.
            // If it moves, "trialEndsAtSource" says that the time now comes from a previous owner's subscription.
            // Changes one row, or none if the organization no longer exists. Nothing about the new owner's own
            // subscription changes. Returns nothing. Err(sqlx::Error) if the database call fails.
            sqlx::query!(
                r#"
                UPDATE "organizationSubscription"
                SET "trialEndsAt" = GREATEST("trialEndsAt", $2),
                    "trialEndsAtSource" = CASE
                        WHEN $2 > COALESCE("trialEndsAt", '-infinity') THEN 'previous_subscription'
                        ELSE "trialEndsAtSource"
                    END,
                    "updatedAt" = $3
                WHERE "organizationId" = $1
                "#,
                job.organization_id,
                subscription.current_period_end(),
                clock_now()
            )
            .execute(&mut *connection)
            .await?;
        }

        return Ok(());
    }

    // 5. Save it.
    let current_period_end = subscription.current_period_end();
    let cancel_at_period_end = subscription.is_cancelled_at_period_end();

    // Updates the organization's ($1) row with the subscription's id, status, period end and if it was cancelled.
    // "pastDueSince" is when the payment first failed. COALESCE keeps the time that is already there while Stripe tries
    // the card again, so the days before locking don't start over. For every other status it is cleared.
    // Changes one row, or none if the organization no longer exists. Returns nothing. Err(sqlx::Error) if the database call fails.
    sqlx::query!(
        r#"
        UPDATE "organizationSubscription"
        SET "stripeSubscriptionId" = $2,
            "status" = $3::"subscriptionStatus",
            "currentPeriodEnd" = $4,
            "cancelAtPeriodEnd" = $5,
            "pastDueSince" = CASE
                WHEN $3::"subscriptionStatus" = 'past_due' THEN COALESCE("pastDueSince", $6)
                ELSE NULL
            END,
            "updatedAt" = $6
        WHERE "organizationId" = $1
        "#,
        job.organization_id,
        subscription.id,
        subscription.status as SubscriptionStatus,
        current_period_end,
        cancel_at_period_end,
        clock_now()
    )
    .execute(&mut *connection)
    .await?;

    Ok(())
}
