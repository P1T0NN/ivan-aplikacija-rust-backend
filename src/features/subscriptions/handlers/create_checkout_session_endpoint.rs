use axum::{Extension, Json, extract::State, http::StatusCode};
use uuid::Uuid;

use crate::{
    errors::AppResult,
    features::{
        auth::auth_types::AuthenticatedUser,
        organizations::organizations_config::SUBSCRIPTION_PAYMENTS_ENABLED,
        ratelimit::{mutations::consume_ratelimit::consume_ratelimit, ratelimit_config::CREATE_CHECKOUT_SESSION},
        subscriptions::{
            mutations::create_checkout_session::create_checkout_session,
            subscriptions_types::CreateCheckoutSessionResponse,
        },
        validation::validation_types::AppPath,
    },
    state::AppState,
};

// POST /organizations/{organization_id}/subscription/checkout, logged-in users only (see subscriptions_routes.rs).
// The owner starts paying for the organization. The app opens the link in the phone's
// browser. That is only allowed in some countries (the US), so check the store rules before releasing it anywhere else.
// No body. Answers 201 with { "url" }: open it, it is Stripe's payment page.
// Afterwards Stripe sends the browser to {STRIPE_REDIRECT_URL}/organizations/{organization_id}?payment=success, or
// ?payment=cancelled. "success" doesn't prove anything, anyone can type it: ask GET .../subscription if it is open.
// 404 "organization" if the caller is not a member, 403 if they are not the owner, 409 if the organization is free or
// already has a subscription, 503 if payments are off, 500 if Stripe fails.
pub async fn create_checkout_session_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    AppPath(organization_id): AppPath<Uuid>,
) -> AppResult<(StatusCode, Json<CreateCheckoutSessionResponse>)> {
    if let Err(error) = consume_ratelimit(&state, Some(&caller.user_id), CREATE_CHECKOUT_SESSION).await {
        return Err(error.into());
    }

    let url = create_checkout_session(
        &state.db,
        state.stripe.as_ref(),
        SUBSCRIPTION_PAYMENTS_ENABLED,
        &caller.user_id,
        organization_id,
    )
    .await?;

    Ok((StatusCode::CREATED, Json(CreateCheckoutSessionResponse { url })))
}
