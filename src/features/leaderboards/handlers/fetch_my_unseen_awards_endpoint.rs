use axum::{Extension, Json, extract::State};

use crate::{
    errors::AppResult,
    features::{
        auth::auth_types::AuthenticatedUser,
        leaderboards::{
            leaderboards_types::FetchMyUnseenAwardsResponse,
            queries::fetch_my_unseen_awards::fetch_my_unseen_awards,
        },
    },
    state::AppState,
};

// GET /me/leaderboard-awards/unseen, logged-in users only (see leaderboards_routes.rs).
// The prizes the caller won and hasn't seen yet, oldest first, for the "you won" message. After showing it, the app
// calls POST /me/leaderboard-awards/seen with their ids.
// Answers 200 with { "awards": [{ "id", "organizationName", "leaderboardName", "teamName", "month", "place", "prize",
// "metric", "score", "currency" }] }, empty if there are none. `teamName` is set if a team the caller led won it on the
// organization's leaderboard, and null if they won it themselves on their team's. `month` is its first day, like "2026-12-01".
// `score` is what the `metric` says: money in the smallest unit of the currency, or a number of sales.
// At most UNSEEN_AWARDS_LIMIT at once. No query string, no rate limit (a read, like the other GET endpoints).
pub async fn fetch_my_unseen_awards_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
) -> AppResult<Json<FetchMyUnseenAwardsResponse>> {
    let awards = fetch_my_unseen_awards(&state.db, &caller.user_id).await?;

    Ok(Json(FetchMyUnseenAwardsResponse { awards }))
}
