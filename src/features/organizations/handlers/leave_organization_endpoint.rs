use axum::{Extension, extract::State, http::StatusCode};
use uuid::Uuid;

use crate::{
    errors::AppResult,
    features::{
        auth::auth_types::AuthenticatedUser,
        organizations::{
            mutations::leave_organization::leave_organization, organizations_config::SUBSCRIPTION_PAYMENTS_ENABLED,
        },
        ratelimit::{mutations::consume_ratelimit::consume_ratelimit, ratelimit_config::LEAVE_ORGANIZATION},
        validation::validation_types::AppPath,
    },
    state::AppState,
};

// POST /organizations/{organization_id}/leave, logged-in users only (see organizations_routes.rs).
// The caller leaves the organization; the rules live in the leave_organization mutation. Answers 204 No Content.
// 404 "organization" if the caller is not a member (or it is deleted),
// 409 if the caller is the owner (they must transfer ownership first) or leads a team (they must transfer that first).
// AppPath turns a malformed id into our JSON 400. No body.
pub async fn leave_organization_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    AppPath(organization_id): AppPath<Uuid>,
) -> AppResult<StatusCode> {
    if let Err(error) = consume_ratelimit(&state, Some(&caller.user_id), LEAVE_ORGANIZATION).await {
        return Err(error.into());
    }

    leave_organization(&state.db, &caller.user_id, organization_id, SUBSCRIPTION_PAYMENTS_ENABLED).await?;

    Ok(StatusCode::NO_CONTENT)
}
