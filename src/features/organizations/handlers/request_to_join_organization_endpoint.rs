use axum::{Extension, extract::State, http::StatusCode};

use crate::{
    errors::AppResult,
    features::{
        auth::auth_types::AuthenticatedUser,
        organizations::{
            mutations::request_to_join_organization::request_to_join_organization,
            organizations_config::SUBSCRIPTION_PAYMENTS_ENABLED,
            organizations_types::RequestToJoinOrganizationRequest,
        },
        ratelimit::{mutations::consume_ratelimit::consume_ratelimit, ratelimit_config::REQUEST_TO_JOIN_ORGANIZATION},
        validation::validation_types::ValidatedJson,
    },
    state::AppState,
};

// POST /organizations/join, logged-in users only (see organizations_routes.rs).
// Body: { "joinCode": "K7QM4XPA" }. The frontend's "Join Organization" page calls this.
// Saves a pending join request; the rules live in the request_to_join_organization mutation.
// Answers 201 Created with an empty body.
// 404 "organization" if no organization has this code,
// 409 if the caller is already a member or already has a pending request there,
// 423 if the organization is locked right now,
// 422 if the code is not 8 characters.
// ValidatedJson must be the last argument: it reads the request body, and axum allows only one body reader, last.
pub async fn request_to_join_organization_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    ValidatedJson(payload): ValidatedJson<RequestToJoinOrganizationRequest>,
) -> AppResult<StatusCode> {
    if let Err(error) = consume_ratelimit(&state, Some(&caller.user_id), REQUEST_TO_JOIN_ORGANIZATION).await {
        return Err(error.into());
    }

    request_to_join_organization(&state.db, &caller.user_id, &payload.join_code, SUBSCRIPTION_PAYMENTS_ENABLED)
        .await?;

    Ok(StatusCode::CREATED)
}
