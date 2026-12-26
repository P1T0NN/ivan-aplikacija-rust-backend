use axum::{Extension, Json, extract::State, http::StatusCode};
use uuid::Uuid;

use crate::{
    errors::AppResult,
    features::{
        auth::auth_types::AuthenticatedUser,
        ratelimit::{mutations::consume_ratelimit::consume_ratelimit, ratelimit_config::CREATE_TEAM},
        teams::{
            mutations::create_team::create_team,
            teams_types::{CreateTeamRequest, CreateTeamResponse},
        },
        validation::validation_types::{AppPath, ValidatedJson},
    },
    state::AppState,
};

// POST /organizations/{organization_id}/teams, logged-in users only (see teams_routes.rs).
// Body: { "name": "...", "description": "..." } (the description is optional). The owner creates a team and becomes its creator, lead and first member;
// the rules live in the create_team mutation. Answers 201 Created with { "teamId": "..." }.
// 404 "organization" if the caller is not a member, 403 if the caller is not the owner,
// 409 if the name is already taken in this organization (ignoring case), 422 if the name is not 1 to 50 characters
// or the description is longer than 100.
// ValidatedJson must be the last argument: it reads the request body, and axum allows only one body reader, last.
pub async fn create_team_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    AppPath(organization_id): AppPath<Uuid>,
    ValidatedJson(payload): ValidatedJson<CreateTeamRequest>,
) -> AppResult<(StatusCode, Json<CreateTeamResponse>)> {
    if let Err(error) = consume_ratelimit(&state, Some(&caller.user_id), CREATE_TEAM).await {
        return Err(error.into());
    }

    let team_id = create_team(&state.db, &caller.user_id, organization_id, payload.name, payload.description).await?;

    Ok((StatusCode::CREATED, Json(CreateTeamResponse { team_id })))
}
