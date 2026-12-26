use axum::{Extension, extract::State, http::StatusCode};
use uuid::Uuid;

use crate::{
    errors::AppResult,
    features::{
        auth::auth_types::AuthenticatedUser,
        organizations::mutations::cancel_my_organization_join_request::cancel_my_organization_join_request,
        ratelimit::{
            mutations::consume_ratelimit::consume_ratelimit, ratelimit_config::CANCEL_MY_ORGANIZATION_JOIN_REQUEST,
        },
        validation::validation_types::AppPath,
    },
    state::AppState,
};

// POST /me/join-requests/{request_id}/cancel, logged-in users only (see organizations_routes.rs).
// Cancels one of the caller's own pending join requests: it is deleted. The rules live in the
// cancel_my_organization_join_request mutation. Answers 204 No Content.
// 404 "join request" if the caller has no request with this id, 409 if it was already accepted or declined.
// AppPath turns a malformed id into our JSON 400. No body.
pub async fn cancel_my_organization_join_request_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    AppPath(join_request_id): AppPath<Uuid>,
) -> AppResult<StatusCode> {
    if let Err(error) = consume_ratelimit(&state, Some(&caller.user_id), CANCEL_MY_ORGANIZATION_JOIN_REQUEST).await {
        return Err(error.into());
    }

    cancel_my_organization_join_request(&state.db, &caller.user_id, join_request_id).await?;

    Ok(StatusCode::NO_CONTENT)
}
