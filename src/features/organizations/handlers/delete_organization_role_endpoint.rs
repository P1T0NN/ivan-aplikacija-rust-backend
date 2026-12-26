use axum::{Extension, extract::State, http::StatusCode};
use uuid::Uuid;

use crate::{
    errors::AppResult,
    features::{
        auth::auth_types::AuthenticatedUser,
        organizations::mutations::delete_organization_role::delete_organization_role,
        ratelimit::{mutations::consume_ratelimit::consume_ratelimit, ratelimit_config::DELETE_ORGANIZATION_ROLE},
        validation::validation_types::AppPath,
    },
    state::AppState,
};

// DELETE /organizations/{organization_id}/roles/{role_id}, logged-in users only (see organizations_routes.rs).
// Deletes a custom role; the rules live in the delete_organization_role mutation. Answers 204 No Content.
// 404 "organization" if the caller is not a member, 403 without manage_roles,
// 404 "role" if the role is not one of this organization's,
// 409 if it is the owner role, the default role, or members still have it.
// The path has two parts, read in order as the tuple (organization id, role id).
// No body: a DELETE sends nothing, so there is no ValidatedJson.
pub async fn delete_organization_role_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    AppPath((organization_id, role_id)): AppPath<(Uuid, Uuid)>,
) -> AppResult<StatusCode> {
    if let Err(error) = consume_ratelimit(&state, Some(&caller.user_id), DELETE_ORGANIZATION_ROLE).await {
        return Err(error.into());
    }

    delete_organization_role(&state.db, &caller.user_id, organization_id, role_id).await?;

    Ok(StatusCode::NO_CONTENT)
}
