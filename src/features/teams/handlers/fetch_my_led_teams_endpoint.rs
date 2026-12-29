use axum::{Extension, Json, extract::State};

use crate::{
    errors::AppResult,
    features::{
        auth::auth_types::AuthenticatedUser,
        organizations::organizations_config::SUBSCRIPTION_PAYMENTS_ENABLED,
        teams::{queries::fetch_my_led_teams::fetch_my_led_teams, teams_types::FetchMyLedTeamsResponse},
    },
    state::AppState,
};

// GET /me/led-teams, logged-in users only (see teams_routes.rs).
// Lists every team the caller leads, in all their organizations, without paging. The "Delete account" screen calls it
// together with GET /me/owned-organizations: each listed team needs a new lead (or to be deleted by the
// organization's owner) before asking for a code. Teams in archived or locked organizations don't block, so they are not listed.
// Answers 200 with { "teams": [{ "id", "name", "organizationId", "organizationName" }] }, empty if they lead none.
// No query string, no rate limit (a read, like the other GET endpoints).
pub async fn fetch_my_led_teams_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
) -> AppResult<Json<FetchMyLedTeamsResponse>> {
    let teams = fetch_my_led_teams(&state.db, &caller.user_id, SUBSCRIPTION_PAYMENTS_ENABLED).await?;

    Ok(Json(FetchMyLedTeamsResponse { teams }))
}
