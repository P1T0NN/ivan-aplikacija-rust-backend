use resend_rs::Resend;
use serde::Deserialize;
use serde_json::Value;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::features::{
    jobs::jobs_config::{INVITE_USER_BY_EMAIL_JOB, SYNC_ORGANIZATION_SUBSCRIPTION_JOB},
    organizations::{
        helpers::invite_user_by_email::invite_user_by_email, organizations_types::InviteUserByEmailJob,
    },
    stripe::stripe_client::StripeClient,
    subscriptions::{
        helpers::sync_organization_subscription::sync_organization_subscription,
        subscriptions_types::SyncOrganizationSubscriptionJob,
    },
};

// Runs the function for the job's type. To add a job: add its type to jobs_config.rs and a match arm here.
// `connection` is the job's transaction: the worker commits it together with marking the job as done, and rolls it back
// if this returns an error. The error text is saved on the job ("lastError"), so it must not contain secrets.
pub async fn dispatch_job(
    connection: &mut PgConnection,
    resend: &Resend,
    resend_from_email: &str,
    stripe: Option<&StripeClient>,
    job_id: &Uuid,
    job_type: &str,
    payload: &Value,
) -> Result<(), String> {
    match job_type {
        INVITE_USER_BY_EMAIL_JOB => {
            // Turns the saved JSON back into the struct. Fails if a field is missing or has the wrong type.
            let job = match InviteUserByEmailJob::deserialize(payload) {
                Ok(job) => job,
                Err(error) => return Err(format!("Invalid payload: {error}")),
            };

            match invite_user_by_email(connection, resend, resend_from_email, job_id, &job).await {
                Ok(()) => Ok(()),
                Err(error) => Err(error.to_string()),
            }
        }
        SYNC_ORGANIZATION_SUBSCRIPTION_JOB => {
            let job = match SyncOrganizationSubscriptionJob::deserialize(payload) {
                Ok(job) => job,
                Err(error) => return Err(format!("Invalid payload: {error}")),
            };

            let Some(stripe) = stripe else {
                return Err("Stripe is not set up: a STRIPE_ variable is missing in .env".to_string());
            };

            match sync_organization_subscription(connection, stripe, &job).await {
                Ok(()) => Ok(()),
                Err(error) => Err(error.to_string()),
            }
        }
        unknown => Err(format!("Unknown job type: {unknown}")),
    }
}
