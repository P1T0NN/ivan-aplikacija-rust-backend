use sqlx::PgPool;
use uuid::Uuid;

use crate::features::{
    organizations::{
        helpers::check_organization_membership_even_if_locked::check_organization_membership_even_if_locked,
        organizations_errors::OrganizationError,
    },
    stripe::{stripe_client::StripeClient, stripe_types::StripeBillingPortalSession},
    subscriptions::{
        helpers::get_organization_subscription::get_organization_subscription,
        subscriptions_errors::SubscriptionError,
    },
    user::user_types::UserId,
};

// The owner manages what they pay for an organization. Returns the link to Stripe's own page (the "customer portal"),
// where they change the card, see the invoices or cancel. Nothing changes here: if they change something there, Stripe
// tells us through the webhook.
// Works also while payments are turned off, and for an organization that was made free later: someone who has a
// subscription must always be able to cancel it.
// NotAMember if the caller is not a member, InsufficientRole if they are not the owner, PaymentsDisabled if a Stripe
// variable is missing in .env, NoSubscription if nobody ever started paying for it.
pub async fn create_billing_portal_session(
    db: &PgPool,
    stripe: Option<&StripeClient>,
    caller_id: &UserId,
    organization_id: Uuid,
) -> Result<String, SubscriptionError> {
    // 1. Only the owner, also while the organization is locked. The page shows invoices and the end of the card number.
    let caller_membership = check_organization_membership_even_if_locked(db, caller_id, organization_id).await?;

    if !caller_membership.is_owner {
        return Err(OrganizationError::InsufficientRole.into());
    }

    let Some(stripe) = stripe else {
        return Err(SubscriptionError::PaymentsDisabled);
    };

    // 2. Find the organization's customer in Stripe. This checks the customer and not the subscription, because right
    // after paying our database may not know about the subscription yet.
    let subscription = get_organization_subscription(db, organization_id).await?;

    let Some(customer_id) = subscription.stripe_customer_id else {
        return Err(SubscriptionError::NoSubscription);
    };

    // 3. Create the link. `return_url` is where Stripe's "back" button goes.
    let return_url = format!("{}/organizations/{organization_id}", stripe.redirect_url);
    let session: StripeBillingPortalSession = stripe
        .post(
            "/v1/billing_portal/sessions",
            &[("customer", customer_id.as_str()), ("return_url", return_url.as_str())],
        )
        .await?;

    Ok(session.url)
}
