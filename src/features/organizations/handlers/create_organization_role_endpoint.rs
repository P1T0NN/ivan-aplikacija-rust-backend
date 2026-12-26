use axum::{Extension, Json, extract::State, http::StatusCode};
use uuid::Uuid;

use crate::{
    errors::AppResult,
    features::{
        auth::auth_types::AuthenticatedUser,
        organizations::{
            mutations::create_organization_role::create_organization_role,
            organizations_types::{CreateOrganizationRoleRequest, CreateOrganizationRoleResponse},
        },
        ratelimit::{mutations::consume_ratelimit::consume_ratelimit, ratelimit_config::CREATE_ORGANIZATION_ROLE},
        validation::validation_types::{AppPath, ValidatedJson},
    },
    state::AppState,
};

// POST /organizations/{organization_id}/roles, logged-in users only (see organizations_routes.rs).
// Body: { "name": "...", "permissions": [...] }. Creates a custom role; the rules live in the
// create_organization_role mutation. Answers 201 Created with { "roleId": "..." }.
// 404 "organization" if the caller is not a member, 403 without manage_roles,
// 409 if the name is already taken in this organization (ignoring case),
// 422 if the name is not 1 to 50 characters, 400 if a permission is not a known value.
// ValidatedJson must be the last argument: it reads the request body, and axum allows only one body reader, last.
pub async fn create_organization_role_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    AppPath(organization_id): AppPath<Uuid>,
    ValidatedJson(payload): ValidatedJson<CreateOrganizationRoleRequest>,
) -> AppResult<(StatusCode, Json<CreateOrganizationRoleResponse>)> {
    if let Err(error) = consume_ratelimit(&state, Some(&caller.user_id), CREATE_ORGANIZATION_ROLE).await {
        return Err(error.into());
    }

    let role_id = create_organization_role(&state.db, &caller.user_id, organization_id, payload.name, payload.permissions).await?;

    Ok((StatusCode::CREATED, Json(CreateOrganizationRoleResponse { role_id })))
}
