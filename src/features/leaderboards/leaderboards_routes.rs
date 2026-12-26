use axum::{
    Router, middleware,
    routing::{get, post},
};

use crate::{
    features::{
        auth::auth_middleware::require_authenticated,
        leaderboards::handlers::{
            fetch_my_unseen_awards_endpoint::fetch_my_unseen_awards_endpoint,
            fetch_organization_leaderboard_endpoint::fetch_organization_leaderboard_endpoint,
            fetch_team_leaderboard_endpoint::fetch_team_leaderboard_endpoint,
            mark_my_awards_seen_endpoint::mark_my_awards_seen_endpoint,
            update_leaderboard_endpoint::update_leaderboard_endpoint,
            update_organization_leaderboard_endpoint::update_organization_leaderboard_endpoint,
        },
    },
    state::AppState,
};

// Leaderboard routes. Any logged-in user may call them (no admin check):
// require_authenticated rejects anonymous callers with 401 and gives handlers the caller as Extension<AuthenticatedUser>.
pub fn leaderboards_routes(state: &AppState) -> Router<AppState> {
    Router::new()
        // GET reads one month's ranking of a team's members (?page=1), PATCH changes the leaderboard (JSON body).
        // Both path parts are read by the handlers' AppPath<(Uuid, Uuid)>.
        .route(
            "/organizations/{organization_id}/teams/{team_id}/leaderboard",
            get(fetch_team_leaderboard_endpoint).patch(update_leaderboard_endpoint),
        )
        // The same for the organization's leaderboard, which ranks its teams.
        .route(
            "/organizations/{organization_id}/leaderboard",
            get(fetch_organization_leaderboard_endpoint).patch(update_organization_leaderboard_endpoint),
        )
        // The prizes the caller won and hasn't seen yet, in all their organizations. For the "you won" message.
        .route("/me/leaderboard-awards/unseen", get(fetch_my_unseen_awards_endpoint))
        // Marks them as seen, so the message is shown only once (their ids come in the JSON body).
        .route("/me/leaderboard-awards/seen", post(mark_my_awards_seen_endpoint))
        .route_layer(middleware::from_fn_with_state(state.clone(), require_authenticated))
}
