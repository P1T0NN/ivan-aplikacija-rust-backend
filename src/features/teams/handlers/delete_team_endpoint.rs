use axum::{Extension, extract::State, http::StatusCode};
use uuid::Uuid;

use crate::{
    errors::AppResult,
    features::{
        auth::auth_types::AuthenticatedUser,
        ratelimit::{mutations::consume_ratelimit::consume_ratelimit, ratelimit_config::DELETE_TEAM},
        teams::mutations::delete_team::delete_team,
        validation::validation_types::AppPath,
    },
    state::AppState,
};

// DELETE /organizations/{organization_id}/teams/{team_id}, logged-in users only (see teams_routes.rs).
// The organization's owner deletes the team for good. The rules live in the delete_team mutation. Answers 204 No Content.
// 404 "organization" if the caller is not a member of it, 403 if the caller is not the owner,
// 404 "team" if the team is not in this organization.
// No body: a DELETE sends nothing, so there is no ValidatedJson.
pub async fn delete_team_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    AppPath((organization_id, team_id)): AppPath<(Uuid, Uuid)>,
) -> AppResult<StatusCode> {
    if let Err(error) = consume_ratelimit(&state, Some(&caller.user_id), DELETE_TEAM).await {
        return Err(error.into());
    }

    delete_team(&state.db, state.background_queue, &caller.user_id, organization_id, team_id).await?;

    Ok(StatusCode::NO_CONTENT)
}
