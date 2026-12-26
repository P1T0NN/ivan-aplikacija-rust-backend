use axum::{Extension, extract::State, http::StatusCode};
use uuid::Uuid;

use crate::{
    errors::AppResult,
    features::{
        auth::auth_types::AuthenticatedUser,
        leaderboards::{
            leaderboards_types::UpdateLeaderboardRequest, mutations::update_leaderboard::update_leaderboard,
        },
        ratelimit::{mutations::consume_ratelimit::consume_ratelimit, ratelimit_config::UPDATE_LEADERBOARD},
        validation::validation_types::{AppPath, ValidatedJson},
    },
    state::AppState,
};

// PATCH /organizations/{organization_id}/teams/{team_id}/leaderboard, logged-in users only (see leaderboards_routes.rs).
// Body: { "name": "...", "metric": "money", "rewards": [{ "place": 1, "prize": "..." }] }.
// Every field is optional: a missing one stays as it is, and "rewards": [] removes the prizes.
// The team's lead or the organization's owner updates the leaderboard.
// The rules live in the update_leaderboard mutation. Answers 204 No Content.
// 404 "organization" if the caller is not a member of it,
// 404 "team" if the team is not in this organization or the caller may not see it,
// 403 if the caller is neither the team's lead nor the owner, 404 "leaderboard" if the team has none,
// 422 if the name is not 1 to 50 characters, or a prize is blank, longer than 100 characters, or for a place that
// can't have one (LEADERBOARD_REWARD_PLACES).
// ValidatedJson must be the last argument: it reads the request body, and axum allows only one body reader, last.
pub async fn update_leaderboard_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    AppPath((organization_id, team_id)): AppPath<(Uuid, Uuid)>,
    ValidatedJson(payload): ValidatedJson<UpdateLeaderboardRequest>,
) -> AppResult<StatusCode> {
    if let Err(error) = consume_ratelimit(&state, Some(&caller.user_id), UPDATE_LEADERBOARD).await {
        return Err(error.into());
    }

    update_leaderboard(&state.db, &caller.user_id, organization_id, team_id, payload).await?;

    Ok(StatusCode::NO_CONTENT)
}
