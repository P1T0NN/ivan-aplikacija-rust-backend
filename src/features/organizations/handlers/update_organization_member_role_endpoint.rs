use axum::{Extension, extract::State, http::StatusCode};
use uuid::Uuid;

use crate::{
    errors::AppResult,
    features::{
        auth::auth_types::AuthenticatedUser,
        organizations::{
            mutations::update_organization_member_role::update_organization_member_role,
            organizations_types::UpdateOrganizationMemberRoleRequest,
        },
        ratelimit::{mutations::consume_ratelimit::consume_ratelimit, ratelimit_config::UPDATE_ORGANIZATION_MEMBER_ROLE},
        user::user_types::UserId,
        validation::validation_types::{AppPath, ValidatedJson},
    },
    state::AppState,
};

// PATCH /organizations/{organization_id}/members/{user_id}, logged-in users only (see organizations_routes.rs).
// Body: { "roleId": "..." }. Moves one member of the organization to another role of the same organization.
// The rules (permission, target, owner role) live in the update_organization_member_role mutation.
// 404 "organization" if the caller is not a member, 403 without change_member_roles,
// 404 "member" if the target user is not a member, 404 "role" if the role is not one of this organization's,
// 409 if the change involves the owner role (only an ownership transfer changes the owner).
// The path has two parts, read in order as the tuple (organization id, user id).
// AppPath turns a malformed id into our JSON 400 (see validation/utils/app_path.rs).
// ValidatedJson must be the last argument: it reads the request body, and axum allows only one body reader, last.
pub async fn update_organization_member_role_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    AppPath((organization_id, target_user_id)): AppPath<(Uuid, UserId)>,
    ValidatedJson(payload): ValidatedJson<UpdateOrganizationMemberRoleRequest>,
) -> AppResult<StatusCode> {
    if let Err(error) = consume_ratelimit(&state, Some(&caller.user_id), UPDATE_ORGANIZATION_MEMBER_ROLE).await {
        return Err(error.into());
    }

    // NOTE FOR ME: We cannot do .await? with "?" here because it is the last expression in the function
    // Well technically I can if I do Ok(update_organization_member_role(...).await?) but I dont prefer that
    match update_organization_member_role(&state.db, &caller.user_id, organization_id, &target_user_id, payload.role_id).await {
        Ok(()) => Ok(StatusCode::NO_CONTENT),
        Err(error) => Err(error.into()),
    }
}
