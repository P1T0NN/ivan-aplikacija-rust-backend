use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::features::stripe::stripe_types::SubscriptionStatus;

// What one organization pays for: its "isFree", and its row in "organizationSubscription" (the free trial and the Stripe
// subscription). An organization without a row there has None everywhere.
// What each column means is written in the migration (create_organization_subscriptions). One thing changed since then:
// after a transfer of ownership, `trial_ends_at` can also be the end of the month the previous owner paid for
// ("trialEndsAtSource" says which, see the migration add_trial_ends_at_source).
// No Serialize on purpose: the Stripe ids are only for the backend, so this is never sent to the frontend as it is.
#[derive(Debug, Clone)]
pub struct OrganizationSubscription {
    pub organization_id: Uuid,
    pub is_free: bool,
    pub trial_ends_at: Option<DateTime<Utc>>,
    // True: `trial_ends_at` is the end of its current owner's own free trial. False: it had no trial, or that time comes
    // from a previous owner (their trial, or the month they paid for).
    pub is_owners_trial: bool,
    pub stripe_customer_id: Option<String>,
    pub stripe_subscription_id: Option<String>,
    pub status: Option<SubscriptionStatus>,
    pub current_period_end: Option<DateTime<Utc>>,
    pub past_due_since: Option<DateTime<Utc>>,
    pub cancel_at_period_end: bool,
}

// Why an organization is locked. "payment_needed" and so on in JSON.
// - PaymentNeeded: nobody ever paid, and it had no trial. - TrialEnded: the trial (or the month a previous owner
//   paid for) is over, and nobody paid.
// - PaymentPastDue: a payment failed, and the extra days are over. - SubscriptionEnded: it was cancelled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LockReason {
    PaymentNeeded,
    TrialEnded,
    PaymentPastDue,
    SubscriptionEnded,
}

// Why an open organization will lock at `locks_at`. "trial" and so on in JSON.
// - Trial: the owner's own free trial is running. - PaymentPastDue: a payment failed, and the extra days are running.
// - SubscriptionCancelled: it was cancelled, and stays open until the end of the paid month.
// - PreviousOwner: it is open for as long as a previous owner's free trial or paid month lasts. Not split into those two:
//   for the new owner both mean the same, they pay before it ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LocksAtReason {
    Trial,
    PaymentPastDue,
    SubscriptionCancelled,
    PreviousOwner,
}

// What the next organization a user creates would get. "free", "trial" or "needs_payment" in JSON.
// - Free: payments are off. - Trial: the user still has their free trial. - NeedsPayment: they already used it, so the
//   organization is locked until they pay.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum NewOrganizationAccess {
    Free,
    Trial,
    NeedsPayment,
}

// What get_subscription_access answers. `lock_reason` None: the organization is open.
// `locks_at`: when an open organization will lock if nobody pays. `locks_at_reason`: why, None exactly when `locks_at` is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SubscriptionAccess {
    pub lock_reason: Option<LockReason>,
    pub locks_at: Option<DateTime<Utc>>,
    pub locks_at_reason: Option<LocksAtReason>,
}

// The answer of GET /organizations/{organization_id}/subscription. `details` is None for everyone except the owner.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FetchOrganizationSubscriptionResponse {
    pub payments_enabled: bool,
    pub is_locked: bool,
    pub details: Option<SubscriptionDetails>,
}

// The part only the owner sees.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SubscriptionDetails {
    pub is_free: bool,
    pub lock_reason: Option<LockReason>,
    pub locks_at: Option<DateTime<Utc>>,
    pub locks_at_reason: Option<LocksAtReason>,
    pub trial_ends_at: Option<DateTime<Utc>>,
    pub status: Option<SubscriptionStatus>,
    pub current_period_end: Option<DateTime<Utc>>,
    pub cancel_at_period_end: bool,
}

// The answer of POST /organizations/{organization_id}/subscription/checkout: the link to Stripe's payment page.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateCheckoutSessionResponse {
    pub url: String,
}

// The answer of POST /organizations/{organization_id}/subscription/portal: the link to Stripe's page for managing it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateBillingPortalSessionResponse {
    pub url: String,
}

// The payload of the "sync_organization_subscription" job, saved as JSON in "job"."payload" and read back by dispatch_job.
// Only the ids: the job asks Stripe for everything else when it runs. The customer's id is in it too, because the
// organization can be deleted for good before the job runs, and its payments must still stop then.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncOrganizationSubscriptionJob {
    pub organization_id: Uuid,
    pub stripe_customer_id: String,
}
