use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    clock::clock_utils::clock_now,
    features::{
        jobs::{
            jobs_config::SYNC_ORGANIZATION_SUBSCRIPTION_JOB, jobs_errors::JobError, jobs_types::JobQueue,
            utils::enqueue_job::enqueue_job,
        },
        stripe::stripe_client::StripeClient,
        subscriptions::{
            subscriptions_errors::SubscriptionError, subscriptions_types::SyncOrganizationSubscriptionJob,
        },
    },
};

// Stripe tells us that something happened. If it is about a subscription of one of our organizations, saves the
// "sync_organization_subscription" job, which then asks Stripe for the current state. So the event is only a signal: what
// it says about the subscription is not used, because events can come twice or in the wrong order.
// Every "not for us" case returns Ok(()) quietly. An error would only make Stripe send the same event again for days.
// There is no caller here: the signature is what proves that it is Stripe.
// PaymentsDisabled if a Stripe variable is missing in .env, Stripe(InvalidSignature) if it doesn't come from Stripe, Job if
// the job can't be saved: then Stripe has to send the event again, so nothing is lost.
pub async fn handle_stripe_event(
    db: &PgPool,
    jobs: &JobQueue,
    stripe: Option<&StripeClient>,
    signature_header: &str,
    body: &[u8],
) -> Result<(), SubscriptionError> {
    let Some(stripe) = stripe else {
        return Err(SubscriptionError::PaymentsDisabled);
    };

    // 1. Is it really from Stripe? Nothing in the body is looked at before this.
    let event = stripe.read_event(signature_header, body)?;

    // 2. Is it about a subscription? These come when one is created, paid, not paid, cancelled or ended.
    if !event.event_type.starts_with("customer.subscription.") {
        return Ok(());
    }

    let Some(customer_id) = event.data.object["customer"].as_str() else {
        return Ok(());
    };

    // 3. Which organization is it?
    // Reads the id of the organization that has this Stripe customer ($1). Changes nothing.
    // Returns Some(id), or None if there is none (see below). Err(sqlx::Error) if the database call fails.
    let organization_id = sqlx::query_scalar!(
        r#"SELECT "organizationId" FROM "organizationSubscription" WHERE "stripeCustomerId" = $1"#,
        customer_id
    )
    .fetch_optional(db)
    .await?;

    // No organization has this customer: it is from a previous owner (after a transfer), or the organization was deleted for
    // good. A payment page that was still open can be paid even then, so the job must stop that subscription too. We wrote
    // the organization's id on the subscription ourselves (create_checkout_session).
    let organization_id = match organization_id {
        Some(organization_id) => Some(organization_id),
        None => {
            let noted_id = event.data.object["metadata"]["organizationId"].as_str();
            noted_id.and_then(|id| Uuid::parse_str(id).ok())
        }
    };

    // Not one of ours, for example made by hand in Stripe's dashboard.
    let Some(organization_id) = organization_id else {
        return Ok(());
    };

    // 4. Save the job.
    let job = SyncOrganizationSubscriptionJob { organization_id, stripe_customer_id: customer_id.to_string() };

    let payload = match serde_json::to_value(job) {
        Ok(payload) => payload,
        Err(error) => return Err(JobError::Payload(error).into()),
    };

    // None, None: a new job, not a failed attempt of an existing one. clock_now(): run it as soon as possible.
    enqueue_job(jobs, None, None, SYNC_ORGANIZATION_SUBSCRIPTION_JOB.to_string(), payload, clock_now()).await?;

    Ok(())
}
