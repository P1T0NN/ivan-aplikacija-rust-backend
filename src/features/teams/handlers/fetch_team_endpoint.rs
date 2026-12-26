use axum::{Extension, Json, extract::State};
use uuid::Uuid;

use crate::{
    errors::AppResult,
    features::{
        auth::auth_types::AuthenticatedUser,
        teams::{queries::fetch_team::fetch_team, teams_types::TeamDetails},
        validation::validation_types::AppPath,
    },
    state::AppState,
};

// GET /organizations/{organization_id}/teams/{team_id}, logged-in users only (see teams_routes.rs).
// Reads one team, for opening its page directly from a link.
// The caller must be in the team or have the view_all_teams permission (the owner always has it).
// Answers 200 with the same fields as one item of the teams list, plus `canManageTeam`: whether the caller may manage
// the team (true for its lead and the owner), `canLeaveTeam`: whether they may leave it (in the team, not its lead),
// and `canViewSales`: whether they may open its sales (its lead, or anyone with view_member_sales).
// 404 "organization" if the caller is not a member of it,
// 404 "team" if the team is not in this organization or the caller may not see it.
pub async fn fetch_team_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    AppPath((organization_id, team_id)): AppPath<(Uuid, Uuid)>,
) -> AppResult<Json<TeamDetails>> {
    let team = fetch_team(&state.db, &caller.user_id, organization_id, team_id).await?;

    Ok(Json(team))
}
