use axum::{Extension, extract::State, http::StatusCode};
use uuid::Uuid;

use crate::{
    errors::AppResult,
    features::{
        auth::auth_types::AuthenticatedUser,
        organizations::mutations::decline_organization_join_request::decline_organization_join_request,
        ratelimit::{mutations::consume_ratelimit::consume_ratelimit, ratelimit_config::DECLINE_ORGANIZATION_JOIN_REQUEST},
        validation::validation_types::AppPath,
    },
    state::AppState,
};

// POST /organizations/{organization_id}/join-requests/{request_id}/decline, logged-in users only
// (see organizations_routes.rs). The request is marked declined; the rules live in the
// decline_organization_join_request mutation. Answers 204 No Content.
// 404 "organization" if the caller is not a member, 403 without manage_join_requests,
// 404 "join request" if this organization has no request with this id,
// 409 if it was already accepted or declined.
// The path has two parts, read in order as the tuple (organization id, join request id).
// AppPath turns a malformed id into our JSON 400. No body.
pub async fn decline_organization_join_request_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    AppPath((organization_id, join_request_id)): AppPath<(Uuid, Uuid)>,
) -> AppResult<StatusCode> {
    if let Err(error) = consume_ratelimit(&state, Some(&caller.user_id), DECLINE_ORGANIZATION_JOIN_REQUEST).await {
        return Err(error.into());
    }

    decline_organization_join_request(&state.db, &caller.user_id, organization_id, join_request_id).await?;

    Ok(StatusCode::NO_CONTENT)
}
