use axum::{Extension, extract::State, http::StatusCode};
use uuid::Uuid;

use crate::{
    errors::AppResult,
    features::{
        auth::auth_types::AuthenticatedUser,
        ratelimit::{mutations::consume_ratelimit::consume_ratelimit, ratelimit_config::UPDATE_TEAM},
        teams::{mutations::update_team::update_team, teams_types::UpdateTeamRequest},
        validation::validation_types::{AppPath, ValidatedJson},
    },
    state::AppState,
};

// PATCH /organizations/{organization_id}/teams/{team_id}, logged-in users only (see teams_routes.rs).
// Body: { "name": "...", "description": "..." }, both optional: a missing field stays as it is, a blank description
// removes it. The team's lead or the organization's owner updates the team.
// The rules live in the update_team mutation. Answers 204 No Content.
// 404 "organization" if the caller is not a member of it,
// 404 "team" if the team is not in this organization or the caller may not see it,
// 403 if the caller is neither the team's lead nor the owner, 409 if the name is already taken in this organization
// (ignoring case), 422 if the name is not 1 to 50 characters or the description is longer than 100.
// ValidatedJson must be the last argument: it reads the request body, and axum allows only one body reader, last.
pub async fn update_team_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    AppPath((organization_id, team_id)): AppPath<(Uuid, Uuid)>,
    ValidatedJson(payload): ValidatedJson<UpdateTeamRequest>,
) -> AppResult<StatusCode> {
    if let Err(error) = consume_ratelimit(&state, Some(&caller.user_id), UPDATE_TEAM).await {
        return Err(error.into());
    }

    update_team(
        &state.db,
        &caller.user_id,
        organization_id,
        team_id,
        payload.name,
        payload.description,
    )
    .await?;

    Ok(StatusCode::NO_CONTENT)
}
