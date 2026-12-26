use axum::{Extension, Json, extract::State};
use uuid::Uuid;

use crate::{
    errors::AppResult,
    features::{
        auth::auth_types::AuthenticatedUser,
        organizations::{
            organizations_types::OrganizationRoleDetails,
            queries::fetch_organization_role::fetch_organization_role,
        },
        validation::validation_types::AppPath,
    },
    state::AppState,
};

// GET /organizations/{organization_id}/roles/{role_id}, logged-in users only (see organizations_routes.rs).
// One role with its permissions: what the frontend loads when a role in the list is clicked.
// 404 "organization" if the caller is not a member, 404 "role" if the role is not one of this organization's.
// The path has two parts, read in order as the tuple (organization id, role id).
// AppPath turns a malformed id into our JSON 400 (see validation/utils/app_path.rs).
pub async fn fetch_organization_role_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    AppPath((organization_id, role_id)): AppPath<(Uuid, Uuid)>,
) -> AppResult<Json<OrganizationRoleDetails>> {
    let role = fetch_organization_role(&state.db, &caller.user_id, organization_id, role_id).await?;

    Ok(Json(role))
}
