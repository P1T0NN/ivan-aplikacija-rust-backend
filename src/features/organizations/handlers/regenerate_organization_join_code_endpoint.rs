use axum::{Extension, Json, extract::State};
use uuid::Uuid;

use crate::{
    errors::AppResult,
    features::{
        auth::auth_types::AuthenticatedUser,
        organizations::{
            mutations::regenerate_organization_join_code::regenerate_organization_join_code,
            organizations_types::OrganizationJoinCodeResponse,
        },
        ratelimit::{mutations::consume_ratelimit::consume_ratelimit, ratelimit_config::REGENERATE_ORGANIZATION_JOIN_CODE},
        validation::validation_types::AppPath,
    },
    state::AppState,
};

// POST /organizations/{organization_id}/join-code/regenerate, logged-in users only (see organizations_routes.rs).
// Gives the organization a new join code; the old one stops working. The rules live in the
// regenerate_organization_join_code mutation.
// Answers 200 OK with { "joinCode": "..." } (an action that returns data, so not 204).
// 404 "organization" if the caller is not a member, 403 without edit_organization.
// AppPath turns a malformed id into our JSON 400. No body.
pub async fn regenerate_organization_join_code_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    AppPath(organization_id): AppPath<Uuid>,
) -> AppResult<Json<OrganizationJoinCodeResponse>> {
    if let Err(error) = consume_ratelimit(&state, Some(&caller.user_id), REGENERATE_ORGANIZATION_JOIN_CODE).await {
        return Err(error.into());
    }

    let join_code = regenerate_organization_join_code(&state.db, &caller.user_id, organization_id).await?;

    Ok(Json(OrganizationJoinCodeResponse { join_code }))
}
