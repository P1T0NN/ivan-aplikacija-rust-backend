use axum::{Extension, Json, extract::State, http::StatusCode};
use uuid::Uuid;

use crate::{
    errors::AppResult,
    features::{
        auth::auth_types::AuthenticatedUser,
        ratelimit::{mutations::consume_ratelimit::consume_ratelimit, ratelimit_config::CREATE_BILLING_PORTAL_SESSION},
        subscriptions::{
            mutations::create_billing_portal_session::create_billing_portal_session,
            subscriptions_types::CreateBillingPortalSessionResponse,
        },
        validation::validation_types::AppPath,
    },
    state::AppState,
};

// POST /organizations/{organization_id}/subscription/portal, logged-in users only (see subscriptions_routes.rs).
// The owner changes the card, sees the invoices or cancels. The app opens the link in the phone's browser.
// No body. Answers 201 with { "url" }: open it right away, it is Stripe's page. The link logs the owner in
// and works only for a short time, so ask for a new one on every click and never save it.
// The "back" button there goes to {STRIPE_REDIRECT_URL}/organizations/{organization_id}.
// 404 "organization" if the caller is not a member, 403 if they are not the owner, 404 "subscription" if nobody ever
// started paying for it, 503 if a Stripe variable is missing in .env, 500 if Stripe fails.
pub async fn create_billing_portal_session_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    AppPath(organization_id): AppPath<Uuid>,
) -> AppResult<(StatusCode, Json<CreateBillingPortalSessionResponse>)> {
    if let Err(error) = consume_ratelimit(&state, Some(&caller.user_id), CREATE_BILLING_PORTAL_SESSION).await {
        return Err(error.into());
    }

    let url = create_billing_portal_session(&state.db, state.stripe.as_ref(), &caller.user_id, organization_id).await?;

    Ok((StatusCode::CREATED, Json(CreateBillingPortalSessionResponse { url })))
}
