use axum::{Extension, extract::State, http::StatusCode};
use uuid::Uuid;

use crate::{
    errors::AppResult,
    features::{
        auth::auth_types::AuthenticatedUser,
        leaderboards::{
            leaderboards_types::UpdateLeaderboardRequest,
            mutations::update_organization_leaderboard::update_organization_leaderboard,
        },
        ratelimit::{mutations::consume_ratelimit::consume_ratelimit, ratelimit_config::UPDATE_LEADERBOARD},
        validation::validation_types::{AppPath, ValidatedJson},
    },
    state::AppState,
};

// PATCH /organizations/{organization_id}/leaderboard, logged-in users only (see leaderboards_routes.rs).
// Body: { "name": "...", "metric": "money", "rewards": [{ "place": 1, "prize": "..." }] }, the same as for a team's.
// Every field is optional: a missing one stays as it is, and "rewards": [] removes the prizes.
// The organization's owner updates the leaderboard that ranks its teams. The prize goes to the lead of the winning team.
// The rules live in the update_organization_leaderboard mutation. Answers 204 No Content.
// 404 "organization" if the caller is not a member of it, 403 if the caller is not the owner,
// 422 if the name is not 1 to 50 characters, or a prize is blank, longer than 100 characters, or for a place that
// can't have one (LEADERBOARD_REWARD_PLACES).
// ValidatedJson must be the last argument: it reads the request body, and axum allows only one body reader, last.
pub async fn update_organization_leaderboard_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    AppPath(organization_id): AppPath<Uuid>,
    ValidatedJson(payload): ValidatedJson<UpdateLeaderboardRequest>,
) -> AppResult<StatusCode> {
    if let Err(error) = consume_ratelimit(&state, Some(&caller.user_id), UPDATE_LEADERBOARD).await {
        return Err(error.into());
    }

    update_organization_leaderboard(&state.db, &caller.user_id, organization_id, payload).await?;

    Ok(StatusCode::NO_CONTENT)
}
