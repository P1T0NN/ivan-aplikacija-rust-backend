use std::collections::HashMap;

use chrono::{DateTime, Utc, serde::{ts_seconds, ts_seconds_option}};
use serde::{Deserialize, Serialize};
use serde_json::Value;

// The state of a Stripe subscription. Maps to the Postgres enum "subscriptionStatus", and to the text Stripe sends:
// PastDue <-> "past_due". So the same enum reads Stripe's answers, saves to the database, and goes to the frontend.
// - Incomplete: the first payment has not succeeded yet. - IncompleteExpired: it never did, and Stripe gave up.
// - Trialing: subscribed during the free trial, the first payment comes when the trial ends.
// - Active: paid for. - PastDue: a payment failed, and Stripe is trying the card again.
// - Canceled: ended for good, a new subscription is needed. - Unpaid: Stripe gave up trying the card.
// - Paused: a trial inside Stripe ended without a card. We don't use those, but Stripe can send it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[sqlx(type_name = "\"subscriptionStatus\"", rename_all = "snake_case")]
#[serde(rename_all = "snake_case")]
pub enum SubscriptionStatus {
    Incomplete,
    IncompleteExpired,
    Trialing,
    Active,
    PastDue,
    Canceled,
    Unpaid,
    Paused,
}

impl SubscriptionStatus {
    /// True if the subscription still exists in Stripe, paid or not. A new one next to it would be a second subscription.
    pub fn is_running(self) -> bool {
        match self {
            Self::Trialing | Self::Active | Self::PastDue | Self::Unpaid | Self::Paused => true,
            Self::Incomplete | Self::IncompleteExpired | Self::Canceled => false,
        }
    }
}

// STRIPE'S ANSWERS. Only the fields we use; serde skips the rest. Stripe's names are snake_case, so no rename_all.

// Every list Stripe returns: { "data": [...] }.
#[derive(Debug, Deserialize)]
pub struct StripeList<T> {
    pub data: Vec<T>,
}

#[derive(Debug, Deserialize)]
pub struct StripeCustomer {
    pub id: String,
}

// One payment page. `url` is null once it is no longer open.
#[derive(Debug, Deserialize)]
pub struct StripeCheckoutSession {
    pub url: Option<String>,
}

// One link to the customer portal, Stripe's page for changing the card, invoices and cancelling.
#[derive(Debug, Deserialize)]
pub struct StripeBillingPortalSession {
    pub url: String,
}

// Stripe sends times as seconds since 1970. ts_seconds turns them into a DateTime, ts_seconds_option also allows null.
#[derive(Debug, Deserialize)]
pub struct StripeSubscription {
    pub id: String,
    pub status: SubscriptionStatus,
    #[serde(with = "ts_seconds")]
    pub created: DateTime<Utc>,
    /// The date it will end, if one is set. Some subscriptions are cancelled this way instead of with the bool below.
    #[serde(with = "ts_seconds_option")]
    pub cancel_at: Option<DateTime<Utc>>,
    pub cancel_at_period_end: bool,
    /// Our own notes on it, like "organizationId". Empty if there are none.
    #[serde(default)]
    pub metadata: HashMap<String, String>,
    /// What is being paid for. Ours always have one item: the monthly price.
    pub items: StripeList<StripeSubscriptionItem>,
}

#[derive(Debug, Deserialize)]
pub struct StripeSubscriptionItem {
    /// When the current month ends. Stripe keeps this on the item, not on the subscription.
    #[serde(with = "ts_seconds")]
    pub current_period_end: DateTime<Utc>,
}

impl StripeSubscription {
    /// When the current month ends. None only if it has no items, which should never happen.
    pub fn current_period_end(&self) -> Option<DateTime<Utc>> {
        self.items.data.iter().map(|item| item.current_period_end).max()
    }

    /// True if it was cancelled and ends when the current month does, whichever of the two ways Stripe used to say it.
    pub fn is_cancelled_at_period_end(&self) -> bool {
        let ends_this_month = match (self.cancel_at, self.current_period_end()) {
            (Some(cancel_at), Some(period_end)) => cancel_at <= period_end,
            (Some(_), None) | (None, _) => false,
        };

        self.cancel_at_period_end || ends_this_month
    }
}

// What Stripe answers when it refuses a request: { "error": { "message": "No such price: ..." } }.
#[derive(Debug, Deserialize)]
pub struct StripeErrorResponse {
    pub error: StripeErrorDetails,
}

#[derive(Debug, Deserialize)]
pub struct StripeErrorDetails {
    pub message: Option<String>,
}

// What Stripe sends to our webhook: { "type": "customer.subscription.updated", "data": { "object": { ... } } }.
#[derive(Debug, Deserialize)]
pub struct StripeEvent {
    /// `type` is a reserved word in Rust, so the field has another name.
    #[serde(rename = "type")]
    pub event_type: String,
    pub data: StripeEventData,
}

#[derive(Debug, Deserialize)]
pub struct StripeEventData {
    /// The thing the event is about, for example a subscription. Every type of event has a different one, so it stays JSON.
    pub object: Value,
}
