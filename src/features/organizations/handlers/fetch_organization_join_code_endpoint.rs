use axum::{Extension, Json, extract::State};
use uuid::Uuid;

use crate::{
    errors::AppResult,
    features::{
        auth::auth_types::AuthenticatedUser,
        organizations::{
            organizations_types::OrganizationJoinCodeResponse,
            queries::fetch_organization_join_code::fetch_organization_join_code,
        },
        validation::validation_types::AppPath,
    },
    state::AppState,
};

// GET /organizations/{organization_id}/join-code, logged-in users only (see organizations_routes.rs).
// Reads the organization's current join code, so the frontend can show it for sharing.
// The rules live in the fetch_organization_join_code query.
// Answers 200 OK with { "joinCode": "..." }.
// 404 "organization" if the caller is not a member, 403 without edit_organization.
// AppPath turns a malformed id into our JSON 400. No body, no rate limit (a read, like the other GET endpoints).
pub async fn fetch_organization_join_code_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    AppPath(organization_id): AppPath<Uuid>,
) -> AppResult<Json<OrganizationJoinCodeResponse>> {
    let join_code = fetch_organization_join_code(&state.db, &caller.user_id, organization_id).await?;

    Ok(Json(OrganizationJoinCodeResponse { join_code }))
}
