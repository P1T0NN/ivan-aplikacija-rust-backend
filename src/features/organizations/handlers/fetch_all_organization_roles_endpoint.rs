use axum::{Extension, Json, extract::State};
use uuid::Uuid;

use crate::{
    errors::AppResult,
    features::{
        auth::auth_types::AuthenticatedUser,
        organizations::{
            organizations_types::FetchAllOrganizationRolesResponse,
            queries::fetch_all_organization_roles::fetch_all_organization_roles,
        },
        validation::validation_types::AppPath,
    },
    state::AppState,
};

// GET /organizations/{organization_id}/roles/all, logged-in users only (see organizations_routes.rs).
// Lists every role of the organization in one response (brief info, no permissions), without paging:
// for pickers such as "Change role", which must show all roles. Same order as the paginated list.
// 404 if the caller is not a member (outsiders can't tell the organization exists). Any member may call it.
// AppPath turns a malformed id into our AppError::BadRequest JSON.
pub async fn fetch_all_organization_roles_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    AppPath(organization_id): AppPath<Uuid>,
) -> AppResult<Json<FetchAllOrganizationRolesResponse>> {
    match fetch_all_organization_roles(&state.db, organization_id, caller.user_id).await {
        Ok(roles) => Ok(Json(FetchAllOrganizationRolesResponse { roles })),
        Err(error) => Err(error.into()),
    }
}
