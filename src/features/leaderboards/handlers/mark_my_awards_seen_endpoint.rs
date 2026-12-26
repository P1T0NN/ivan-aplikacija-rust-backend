use axum::{Extension, extract::State, http::StatusCode};

use crate::{
    errors::AppResult,
    features::{
        auth::auth_types::AuthenticatedUser,
        leaderboards::{
            leaderboards_types::MarkMyAwardsSeenRequest, mutations::mark_my_awards_seen::mark_my_awards_seen,
        },
        ratelimit::{mutations::consume_ratelimit::consume_ratelimit, ratelimit_config::MARK_MY_AWARDS_SEEN},
        validation::validation_types::ValidatedJson,
    },
    state::AppState,
};

// POST /me/leaderboard-awards/seen, logged-in users only (see leaderboards_routes.rs).
// Body: { "awardIds": ["..."] }, the ids from GET /me/leaderboard-awards/unseen whose "you won" message was shown.
// Answers 204 No Content, also if some were already seen, so sending the same ids again is safe.
// 422 if the list is empty or longer than UNSEEN_AWARDS_LIMIT.
// ValidatedJson must be the last argument: it reads the request body, and axum allows only one body reader, last.
pub async fn mark_my_awards_seen_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    ValidatedJson(payload): ValidatedJson<MarkMyAwardsSeenRequest>,
) -> AppResult<StatusCode> {
    if let Err(error) = consume_ratelimit(&state, Some(&caller.user_id), MARK_MY_AWARDS_SEEN).await {
        return Err(error.into());
    }

    mark_my_awards_seen(&state.db, &caller.user_id, &payload.award_ids).await?;

    Ok(StatusCode::NO_CONTENT)
}
