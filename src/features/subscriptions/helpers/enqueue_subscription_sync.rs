use sqlx::PgConnection;
use uuid::Uuid;

use crate::features::{
    jobs::{
        jobs_config::SYNC_ORGANIZATION_SUBSCRIPTION_JOB, jobs_errors::JobError,
        utils::enqueue_job_in_transaction::enqueue_job_in_transaction,
    },
    subscriptions::subscriptions_types::SyncOrganizationSubscriptionJob,
};

// Archiving, restoring and transferring an organization call this: the job then stops its payments in Stripe, or turns
// them back on.
// Does nothing if nobody ever started paying for the organization. Also works while payments are off, because a
// subscription from before can still be running.
// `connection` is the transaction that archives, restores or transfers it, so that is never saved without this job.
// The caller must wake the worker after committing (see enqueue_job_in_transaction).
pub async fn enqueue_subscription_sync(
    connection: &mut PgConnection,
    organization_id: Uuid,
) -> Result<(), JobError> {
    // Reads the organization's ($1) customer id in Stripe. Changes nothing.
    // Returns Some(id), or None if it has no row or no customer: IS NOT NULL leaves the row out then.
    // Err(sqlx::Error) if the database call fails. `!` tells sqlx the value is never NULL.
    let customer_id = sqlx::query_scalar!(
        r#"
        SELECT "stripeCustomerId" AS "stripe_customer_id!"
        FROM "organizationSubscription"
        WHERE "organizationId" = $1 AND "stripeCustomerId" IS NOT NULL
        "#,
        organization_id
    )
    .fetch_optional(&mut *connection)
    .await?;

    let Some(stripe_customer_id) = customer_id else {
        return Ok(());
    };

    let payload = match serde_json::to_value(SyncOrganizationSubscriptionJob { organization_id, stripe_customer_id }) {
        Ok(payload) => payload,
        Err(error) => return Err(JobError::Payload(error)),
    };

    enqueue_job_in_transaction(connection, SYNC_ORGANIZATION_SUBSCRIPTION_JOB, payload).await
}
