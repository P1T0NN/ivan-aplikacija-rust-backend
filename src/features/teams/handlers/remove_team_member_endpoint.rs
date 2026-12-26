use axum::{Extension, extract::State, http::StatusCode};
use uuid::Uuid;

use crate::{
    errors::AppResult,
    features::{
        auth::auth_types::AuthenticatedUser,
        ratelimit::{mutations::consume_ratelimit::consume_ratelimit, ratelimit_config::REMOVE_TEAM_MEMBER},
        teams::mutations::remove_team_member::remove_team_member,
        user::user_types::UserId,
        validation::validation_types::AppPath,
    },
    state::AppState,
};

// DELETE /organizations/{organization_id}/teams/{team_id}/members/{user_id}, logged-in users only (see teams_routes.rs).
// The team's lead or the organization's owner removes one member from the team (they stay in the organization).
// The rules live in the remove_team_member mutation. Answers 204 No Content.
// 404 "organization" if the caller is not a member of it,
// 404 "team" if the team is not in this organization or the caller may not see it,
// 403 if the caller is neither the team's lead nor the owner, 409 if the user is the team's lead,
// 404 "team member" if the user is not in the team.
// No body: a DELETE sends nothing, so there is no ValidatedJson.
pub async fn remove_team_member_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    AppPath((organization_id, team_id, target_user_id)): AppPath<(Uuid, Uuid, UserId)>,
) -> AppResult<StatusCode> {
    if let Err(error) = consume_ratelimit(&state, Some(&caller.user_id), REMOVE_TEAM_MEMBER).await {
        return Err(error.into());
    }

    remove_team_member(&state.db, &caller.user_id, organization_id, team_id, &target_user_id).await?;

    Ok(StatusCode::NO_CONTENT)
}
