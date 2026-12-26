use axum::{Extension, extract::State, http::StatusCode};
use uuid::Uuid;

use crate::{
    errors::AppResult,
    features::{
        auth::auth_types::AuthenticatedUser,
        organizations::{
            mutations::update_organization_role::update_organization_role,
            organizations_types::UpdateOrganizationRoleRequest,
        },
        ratelimit::{mutations::consume_ratelimit::consume_ratelimit, ratelimit_config::UPDATE_ORGANIZATION_ROLE},
        validation::validation_types::{AppPath, ValidatedJson},
    },
    state::AppState,
};

// PATCH /organizations/{organization_id}/roles/{role_id}, logged-in users only (see organizations_routes.rs).
// Body: { "name"?: "...", "permissions"?: [...] }. Renames a role and/or replaces its permissions;
// the rules live in the update_organization_role mutation. Answers 204 No Content.
// 404 "organization" if the caller is not a member, 403 without manage_roles,
// 404 "role" if the role is not one of this organization's, 409 if it is the owner role,
// 409 if the new name is already taken in this organization (ignoring case),
// 422 if the new name is not 1 to 50 characters, 400 if a permission is not a known value.
// The path has two parts, read in order as the tuple (organization id, role id).
// ValidatedJson must be the last argument: it reads the request body, and axum allows only one body reader, last.
pub async fn update_organization_role_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    AppPath((organization_id, role_id)): AppPath<(Uuid, Uuid)>,
    ValidatedJson(payload): ValidatedJson<UpdateOrganizationRoleRequest>,
) -> AppResult<StatusCode> {
    if let Err(error) = consume_ratelimit(&state, Some(&caller.user_id), UPDATE_ORGANIZATION_ROLE).await {
        return Err(error.into());
    }

    update_organization_role(&state.db, &caller.user_id, organization_id, role_id, payload.name, payload.permissions).await?;

    Ok(StatusCode::NO_CONTENT)
}
