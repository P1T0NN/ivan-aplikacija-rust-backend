use chrono::TimeDelta;
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    clock::clock_utils::clock_now,
    features::{
        organizations::{
            helpers::check_organization_membership_even_if_locked::check_organization_membership_even_if_locked,
            organizations_errors::OrganizationError,
        },
        stripe::{
            stripe_client::StripeClient,
            stripe_config::SHORTEST_STRIPE_TRIAL_IN_HOURS,
            stripe_errors::StripeError,
            stripe_types::{StripeCheckoutSession, StripeList, StripeSubscription},
        },
        subscriptions::{
            helpers::{
                create_stripe_customer::create_stripe_customer,
                get_organization_subscription::get_organization_subscription,
            },
            subscriptions_errors::SubscriptionError,
        },
        user::user_types::UserId,
    },
};

// The owner starts paying for an organization. Returns the link to Stripe's payment page.
// Nothing is paid or opened here: Stripe tells us later, through the webhook, that the owner really paid.
// `payments_enabled` is SUBSCRIPTION_PAYMENTS_ENABLED, passed in so the tests can check both.
// NotAMember if the caller is not a member, InsufficientRole if they are not the owner, PaymentsDisabled if payments are
// off, OrganizationIsFree if it never has to be paid for, AlreadySubscribed if it already has a subscription.
pub async fn create_checkout_session(
    db: &PgPool,
    stripe: Option<&StripeClient>,
    payments_enabled: bool,
    caller_id: &UserId,
    organization_id: Uuid,
) -> Result<String, SubscriptionError> {
    // 1. Only the owner pays, also while the organization is locked: paying is what opens it again.
    let caller_membership = check_organization_membership_even_if_locked(db, caller_id, organization_id).await?;

    if !caller_membership.is_owner {
        return Err(OrganizationError::InsufficientRole.into());
    }

    let Some(stripe) = stripe.filter(|_| payments_enabled) else {
        return Err(SubscriptionError::PaymentsDisabled);
    };

    // 2. It must be an organization that has to be paid for.
    let subscription = get_organization_subscription(db, organization_id).await?;

    if subscription.is_free {
        return Err(SubscriptionError::OrganizationIsFree);
    }

    // 3. Find the organization's customer in Stripe, or create it the first time.
    let customer_id = match subscription.stripe_customer_id {
        Some(customer_id) => {
            // Never let the owner pay twice. This asks Stripe, not our database, because right after paying our
            // database may not know about it yet. Stripe leaves out the cancelled ones by itself.
            let subscriptions: StripeList<StripeSubscription> =
                stripe.get("/v1/subscriptions", &[("customer", customer_id.as_str())]).await?;

            if subscriptions.data.iter().any(|subscription| subscription.status.is_running()) {
                return Err(SubscriptionError::AlreadySubscribed);
            }

            // If a payment page is still open from an earlier click (they work for 24 hours), use that one again.
            // Two open pages could both be paid.
            let open_sessions: StripeList<StripeCheckoutSession> = stripe
                .get("/v1/checkout/sessions", &[("customer", customer_id.as_str()), ("status", "open"), ("limit", "1")])
                .await?;

            if let Some(url) = open_sessions.data.into_iter().find_map(|session| session.url) {
                return Ok(url);
            }

            customer_id
        }
        None => create_stripe_customer(db, stripe, caller_id, organization_id).await?,
    };

    // 4. Create the payment page.
    let organization_id_text = organization_id.to_string();
    let page_url = format!("{}/organizations/{organization_id}", stripe.redirect_url);
    let success_url = format!("{page_url}?payment=success");
    let cancel_url = format!("{page_url}?payment=cancelled");

    let mut form = vec![
        ("mode", "subscription"),
        ("customer", customer_id.as_str()),
        ("line_items[0][price]", stripe.price_id.as_str()),
        ("line_items[0][quantity]", "1"),
        ("success_url", success_url.as_str()),
        ("cancel_url", cancel_url.as_str()),
        // So the webhook knows which organization was paid for.
        ("subscription_data[metadata][organizationId]", organization_id_text.as_str()),
    ];

    // Paying during the free trial doesn't lose the days that are left: Stripe takes the first payment when it ends.
    // With less than 49 hours left, the owner gets a bit more, because Stripe doesn't allow a shorter trial.
    let now = clock_now();
    let trial_end = match subscription.trial_ends_at {
        Some(trial_ends_at) if trial_ends_at > now => {
            let earliest = now + TimeDelta::hours(SHORTEST_STRIPE_TRIAL_IN_HOURS);
            Some(trial_ends_at.max(earliest).timestamp().to_string())
        }
        Some(_) | None => None,
    };

    if let Some(trial_end) = &trial_end {
        form.push(("subscription_data[trial_end]", trial_end.as_str()));
    }

    let session: StripeCheckoutSession = stripe.post("/v1/checkout/sessions", &form).await?;

    match session.url {
        Some(url) => Ok(url),
        None => Err(StripeError::MissingCheckoutUrl.into()),
    }
}
