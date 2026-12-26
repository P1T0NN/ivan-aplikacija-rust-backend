use axum::{Extension, Json, extract::State};
use uuid::Uuid;

use crate::{
    errors::AppResult,
    features::{
        auth::auth_types::AuthenticatedUser,
        leaderboards::{
            leaderboards_types::{FetchLeaderboardQuery, FetchOrganizationLeaderboardResponse},
            queries::fetch_organization_leaderboard::fetch_organization_leaderboard,
        },
        pagination::{
            pagination_config::PAGINATION_CONFIG,
            utils::{
                calculate_next_offset_page::calculate_next_offset_page,
                calculate_offset_pagination::calculate_offset_pagination,
            },
        },
        validation::validation_types::{AppPath, AppQuery},
    },
    state::AppState,
};

// GET /organizations/{organization_id}/leaderboard?page=1, logged-in users only (see leaderboards_routes.rs).
// One month's ranking of the organization's teams, best first, with offset pagination.
// Optional: `month`, any day of the month to show like 2026-12-01 (this month when missing).
// For every member of the organization.
// Answers 200 with { "leaderboard": { "id", "name", "metric", "rewards": [{ "place", "prize" }], "currency",
// "timeZone", "month", "firstMonth", "currentMonth", "monthEnd" }, "standings": [{ "teamId", "name", "rank", "score",
// "isYourTeam", "canOpen" }], "yourTeams", "winners": [{ "id", "userId", "name", "image", "teamName", "place", "prize", "metric",
// "score", "isYou" }], "canEditLeaderboard", "total", "pageSize", "nextPage" }.
// `winners` is who won the prizes of the shown month: `teamName` is the team, and `name` its lead, who got the prize.
// Empty for the current month, or if nobody won.
// `score` is what the leaderboard's `metric` says: money in the smallest unit of the currency, or a number of sales.
// `rewards` are the prizes as they are now, so show them only for the current month.
// `yourTeams` are the teams the caller is in, whichever page is shown; empty if they are in none.
// `canOpen` is true if the caller may see that team: they are in it, or have the view_all_teams permission (the owner
// always has it). The team's own endpoints answer 404 "team" when it is false.
// 400 if the month is malformed, 404 "organization" if the caller is not a member of it,
// 422 with a "page" field error if the page is below 1.
// No body, no rate limit (a read, like the other GET endpoints).
pub async fn fetch_organization_leaderboard_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    AppPath(organization_id): AppPath<Uuid>,
    AppQuery(query): AppQuery<FetchLeaderboardQuery>,
) -> AppResult<Json<FetchOrganizationLeaderboardResponse>> {
    let page = query.page;
    let page_size = PAGINATION_CONFIG.max_page_size;
    let (limit, offset) = calculate_offset_pagination(page, page_size)?;

    let standings_page =
        fetch_organization_leaderboard(&state.db, &caller.user_id, organization_id, query.month, limit, offset).await?;

    let total = standings_page.leaderboard.team_count;

    Ok(Json(FetchOrganizationLeaderboardResponse {
        leaderboard: standings_page.leaderboard,
        standings: standings_page.standings,
        your_teams: standings_page.your_teams,
        winners: standings_page.winners,
        can_edit_leaderboard: standings_page.can_edit_leaderboard,
        total,
        page_size: limit,
        next_page: calculate_next_offset_page(page, page_size, total),
    }))
}
