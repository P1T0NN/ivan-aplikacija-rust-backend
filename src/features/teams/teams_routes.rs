use axum::{
    Router, middleware,
    routing::{delete, get, post},
};

use crate::{
    features::{
        auth::auth_middleware::require_authenticated,
        teams::handlers::{
            add_team_member_endpoint::add_team_member_endpoint, create_team_endpoint::create_team_endpoint,
            delete_team_endpoint::delete_team_endpoint,
            fetch_members_not_in_team_endpoint::fetch_members_not_in_team_endpoint,
            fetch_my_led_teams_endpoint::fetch_my_led_teams_endpoint,
            fetch_organization_teams_endpoint::fetch_organization_teams_endpoint,
            fetch_team_endpoint::fetch_team_endpoint,
            fetch_team_members_endpoint::fetch_team_members_endpoint, leave_team_endpoint::leave_team_endpoint,
            remove_team_member_endpoint::remove_team_member_endpoint, update_team_endpoint::update_team_endpoint,
            transfer_team_lead_endpoint::transfer_team_lead_endpoint,
        },
    },
    state::AppState,
};

// Team routes. Any logged-in user may call them (no admin check):
// require_authenticated rejects anonymous callers with 401 and gives handlers the caller as Extension<AuthenticatedUser>.
pub fn teams_routes(state: &AppState) -> Router<AppState> {
    Router::new()
        // Every team the caller leads, in all their organizations. For the "Delete account" screen.
        .route("/me/led-teams", get(fetch_my_led_teams_endpoint))
        // GET lists the teams the caller may see (?page=1), POST creates one (its name comes in the JSON body).
        // {organization_id} is read by the handlers' AppPath<Uuid>.
        .route(
            "/organizations/{organization_id}/teams",
            get(fetch_organization_teams_endpoint).post(create_team_endpoint),
        )
        // {organization_id} and {team_id} are read by the handler's AppPath<(Uuid, Uuid)>;
        // the new lead's user id comes in the JSON body.
        .route(
            "/organizations/{organization_id}/teams/{team_id}/transfer-lead",
            post(transfer_team_lead_endpoint),
        )
        // {organization_id} and {team_id} are read by the handler's AppPath<(Uuid, Uuid)>;
        // GET lists the members (?page=1), POST adds one (their user id comes in the JSON body).
        .route(
            "/organizations/{organization_id}/teams/{team_id}/members",
            get(fetch_team_members_endpoint).post(add_team_member_endpoint),
        )
        // Organization members who can still be added to the team (?page=1&search=og).
        .route(
            "/organizations/{organization_id}/teams/{team_id}/members-not-in-team",
            get(fetch_members_not_in_team_endpoint),
        )
        // The three path parts are read by the handler's AppPath<(Uuid, Uuid, UserId)>.
        .route(
            "/organizations/{organization_id}/teams/{team_id}/members/{user_id}",
            delete(remove_team_member_endpoint),
        )
        .route("/organizations/{organization_id}/teams/{team_id}/leave", post(leave_team_endpoint))
        // GET reads the team, PATCH changes its name and/or description (JSON body), DELETE deletes it.
        .route(
            "/organizations/{organization_id}/teams/{team_id}",
            get(fetch_team_endpoint).patch(update_team_endpoint).delete(delete_team_endpoint),
        )
        .route_layer(middleware::from_fn_with_state(state.clone(), require_authenticated))
}
