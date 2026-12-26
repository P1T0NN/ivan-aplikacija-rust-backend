use axum::{Extension, extract::State, http::StatusCode};
use uuid::Uuid;

use crate::{
    errors::AppResult,
    features::{
        auth::auth_types::AuthenticatedUser,
        ratelimit::{mutations::consume_ratelimit::consume_ratelimit, ratelimit_config::LEAVE_TEAM},
        teams::mutations::leave_team::leave_team,
        validation::validation_types::AppPath,
    },
    state::AppState,
};

// POST /organizations/{organization_id}/teams/{team_id}/leave, logged-in users only (see teams_routes.rs).
// The caller leaves the team (they stay in the organization). The rules live in the leave_team mutation.
// Answers 204 No Content. No body.
// 404 "organization" if the caller is not a member of it,
// 404 "team" if the team is not in this organization or the caller may not see it,
// 409 if the caller is the team's lead (they must transfer the lead first),
// 404 "team member" if they are not in the team but may see it.
pub async fn leave_team_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    AppPath((organization_id, team_id)): AppPath<(Uuid, Uuid)>,
) -> AppResult<StatusCode> {
    if let Err(error) = consume_ratelimit(&state, Some(&caller.user_id), LEAVE_TEAM).await {
        return Err(error.into());
    }

    leave_team(&state.db, &caller.user_id, organization_id, team_id).await?;

    Ok(StatusCode::NO_CONTENT)
}
