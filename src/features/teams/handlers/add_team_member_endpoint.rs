use axum::{Extension, extract::State, http::StatusCode};
use uuid::Uuid;

use crate::{
    errors::AppResult,
    features::{
        auth::auth_types::AuthenticatedUser,
        ratelimit::{mutations::consume_ratelimit::consume_ratelimit, ratelimit_config::ADD_TEAM_MEMBER},
        teams::{mutations::add_team_member::add_team_member, teams_types::AddTeamMemberRequest},
        validation::validation_types::{AppPath, ValidatedJson},
    },
    state::AppState,
};

// POST /organizations/{organization_id}/teams/{team_id}/members, logged-in users only (see teams_routes.rs).
// Body: { "userId": "..." }. The team's lead or the organization's owner adds a member of the organization to the team.
// The rules live in the add_team_member mutation. Answers 201 Created with an empty body.
// 404 "organization" if the caller is not a member of it,
// 404 "team" if the team is not in this organization or the caller may not see it,
// 403 if the caller is neither the team's lead nor the owner, 404 "member" if the user is not in the organization,
// 409 if the user is already in the team.
// ValidatedJson must be the last argument: it reads the request body, and axum allows only one body reader, last.
pub async fn add_team_member_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    AppPath((organization_id, team_id)): AppPath<(Uuid, Uuid)>,
    ValidatedJson(payload): ValidatedJson<AddTeamMemberRequest>,
) -> AppResult<StatusCode> {
    if let Err(error) = consume_ratelimit(&state, Some(&caller.user_id), ADD_TEAM_MEMBER).await {
        return Err(error.into());
    }

    add_team_member(&state.db, &caller.user_id, organization_id, team_id, &payload.user_id).await?;

    Ok(StatusCode::CREATED)
}
