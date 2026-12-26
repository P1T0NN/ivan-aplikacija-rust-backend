use axum::{Extension, extract::State, http::StatusCode};
use uuid::Uuid;

use crate::{
    errors::AppResult,
    features::{
        auth::auth_types::AuthenticatedUser,
        organizations::{
            mutations::remove_organization_member::remove_organization_member,
        },
        ratelimit::{mutations::consume_ratelimit::consume_ratelimit, ratelimit_config::REMOVE_ORGANIZATION_MEMBER},
        user::user_types::UserId,
        validation::validation_types::AppPath,
    },
    state::AppState,
};

// DELETE /organizations/{organization_id}/members/{user_id}, logged-in users only (see organizations_routes.rs).
// Removes one member from the organization. The rules (permission, target, owner) live in the
// remove_organization_member mutation.
// 404 "organization" if the caller is not a member, 403 without remove_members,
// 404 "member" if the target user is not a member,
// 409 if the target is the owner (only an ownership transfer changes the owner) or leads a team here.
// The path has two parts, read in order as the tuple (organization id, user id of the member to remove).
// AppPath turns a malformed id into our JSON 400 (see validation/utils/app_path.rs).
// No body: a DELETE sends nothing, so there is no ValidatedJson.
pub async fn remove_organization_member_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    AppPath((organization_id, target_user_id)): AppPath<(Uuid, UserId)>,
) -> AppResult<StatusCode> {
    if let Err(error) = consume_ratelimit(&state, Some(&caller.user_id), REMOVE_ORGANIZATION_MEMBER).await {
        return Err(error.into());
    }

    remove_organization_member(&state.db, &caller.user_id, organization_id, &target_user_id).await?;

    Ok(StatusCode::NO_CONTENT)
}
