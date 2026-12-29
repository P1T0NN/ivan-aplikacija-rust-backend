use axum::{
    Router, middleware,
    routing::{get, post},
};

use crate::{
    features::{
        auth::auth_middleware::require_authenticated,
        subscriptions::handlers::{
            create_billing_portal_session_endpoint::create_billing_portal_session_endpoint,
            create_checkout_session_endpoint::create_checkout_session_endpoint,
            fetch_organization_subscription_endpoint::fetch_organization_subscription_endpoint,
            stripe_webhook_endpoint::stripe_webhook_endpoint,
        },
    },
    state::AppState,
};

// Subscription routes. Any logged-in user may call them (no admin check), except the webhook, which is only for Stripe.
// require_authenticated rejects anonymous callers with 401 and gives handlers the caller as Extension<AuthenticatedUser>.
pub fn subscriptions_routes(state: &AppState) -> Router<AppState> {
    Router::new()
        // Is the organization open or locked, and for its owner also why.
        .route("/organizations/{organization_id}/subscription", get(fetch_organization_subscription_endpoint))
        // The owner starts paying: answers with a link to Stripe's payment page.
        .route("/organizations/{organization_id}/subscription/checkout", post(create_checkout_session_endpoint))
        // The owner changes the card, sees invoices or cancels: answers with a link to Stripe's page.
        .route("/organizations/{organization_id}/subscription/portal", post(create_billing_portal_session_endpoint))
        .route_layer(middleware::from_fn_with_state(state.clone(), require_authenticated))
        // Stripe tells us that a subscription changed. Must stay below route_layer: that only covers the routes above it,
        // and Stripe has no login. It proves who it is with a signature.
        .route("/webhooks/stripe", post(stripe_webhook_endpoint))
}
