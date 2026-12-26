use axum::{Extension, Json, extract::State};
use uuid::Uuid;

use crate::{
    errors::AppResult,
    features::{
        auth::auth_types::AuthenticatedUser,
        leaderboards::{
            leaderboards_types::{FetchLeaderboardQuery, FetchTeamLeaderboardResponse},
            queries::fetch_team_leaderboard::fetch_team_leaderboard,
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

// GET /organizations/{organization_id}/teams/{team_id}/leaderboard?page=1, logged-in users only
// (see leaderboards_routes.rs).
// One month's ranking of a team's members, best first, with offset pagination.
// Optional: `month`, any day of the month to show like 2026-12-01 (this month when missing).
// For anyone in the team and anyone with the view_all_teams permission (the owner always has it).
// Answers 200 with { "leaderboard": { "id", "name", "metric", "rewards": [{ "place", "prize" }], "currency",
// "timeZone", "month", "firstMonth", "currentMonth", "monthEnd" }, "standings": [{ "userId", "name", "image", "rank",
// "score", "isYou" }], "you", "winners": [{ "id", "userId", "name", "image", "teamName", "place", "prize", "metric",
// "score", "isYou" }], "canEditLeaderboard", "total", "pageSize", "nextPage" }.
// `winners` is who won the prizes of the shown month, best place first; empty for the current month, or if nobody won.
// Its `teamName` is always null here: it is only used on the organization's leaderboard.
// `score` is what the leaderboard's `metric` says: money in the smallest unit of the currency, or a number of sales.
// `rewards` are the prizes as they are now, so show them only for the current month.
// `you` is the caller's own place, whichever page is shown; null if they are not in the team.
// 400 if the month is malformed, 404 "organization" if the caller is not a member of it,
// 404 "team" if the caller may not see the team, 404 "leaderboard" if the team is not in this organization,
// 422 with a "page" field error if the page is below 1.
// No body, no rate limit (a read, like the other GET endpoints).
pub async fn fetch_team_leaderboard_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    AppPath((organization_id, team_id)): AppPath<(Uuid, Uuid)>,
    AppQuery(query): AppQuery<FetchLeaderboardQuery>,
) -> AppResult<Json<FetchTeamLeaderboardResponse>> {
    let page = query.page;
    let page_size = PAGINATION_CONFIG.max_page_size;
    let (limit, offset) = calculate_offset_pagination(page, page_size)?;

    let standings_page =
        fetch_team_leaderboard(&state.db, &caller.user_id, organization_id, team_id, query.month, limit, offset).await?;

    let total = standings_page.leaderboard.member_count;

    Ok(Json(FetchTeamLeaderboardResponse {
        leaderboard: standings_page.leaderboard,
        standings: standings_page.standings,
        you: standings_page.you,
        winners: standings_page.winners,
        can_edit_leaderboard: standings_page.can_edit_leaderboard,
        total,
        page_size: limit,
        next_page: calculate_next_offset_page(page, page_size, total),
    }))
}
