use axum::{Extension, Json, extract::State};
use uuid::Uuid;

use crate::{
    errors::AppResult,
    features::{
        auth::auth_types::AuthenticatedUser,
        pagination::{
            pagination_config::PAGINATION_CONFIG,
            utils::{
                calculate_next_offset_page::calculate_next_offset_page,
                calculate_offset_pagination::calculate_offset_pagination,
            },
        },
        sales::{
            queries::fetch_sales_for_team::fetch_sales_for_team,
            sales_types::{FetchSalesForTeamQuery, FetchSalesForTeamResponse, TeamSalesFilters},
        },
        validation::validation_types::{AppPath, AppQuery},
    },
    state::AppState,
};

// GET /organizations/{organization_id}/teams/{team_id}/sales?page=1, logged-in users only (see sales_routes.rs).
// Lists one page of the sales recorded for a team, with offset pagination.
// Optional: `from` and `to` (recorded at or after / before this moment, like 2026-12-01T00:00:00Z), and
// `sort`: "newest" (default), "oldest", "highest_amount" or "lowest_amount".
// Also optional, but only together: `previousFrom` and `previousTo`, an earlier period to compare with.
// `previousTotal` and `previousTotalAmount` are its totals, with the same filters. Without it both are null.
// For the team's lead and anyone with the view_member_sales permission (the owner always has it).
// Answers 200 with { "teamName", "sales": [{ "id", "amount", "sellerId", "sellerName", "sellerImage",
// "fields": [{ "name", "value" }], "createdAt", "canDelete" }], "total", "totalAmount",
// "previousTotal", "previousTotalAmount", "pageSize", "nextPage" }.
// `total` and `totalAmount` cover every sale that matches the filters. `teamName` is the same whatever they are.
// 400 if a date or the sort is malformed, 404 "organization" if the caller is not a member of it,
// 404 "team" if the team is not in this organization or the caller may not see it,
// 403 if they may see the team, but not its sales, 422 with a "page" field error if the page is below 1,
// 422 with a "to" field error if `to` is not after `from`, or they are more than 366 days apart,
// 422 with a "previousTo" field error for the same two mistakes in the earlier period, and with a "previousFrom" or
// "previousTo" field error if that one is missing.
// No body, no rate limit (a read, like the other GET endpoints).
pub async fn fetch_sales_for_team_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    AppPath((organization_id, team_id)): AppPath<(Uuid, Uuid)>,
    AppQuery(query): AppQuery<FetchSalesForTeamQuery>,
) -> AppResult<Json<FetchSalesForTeamResponse>> {
    let page = query.page;
    let page_size = PAGINATION_CONFIG.max_page_size;
    let (limit, offset) = calculate_offset_pagination(page, page_size)?;

    let filters = TeamSalesFilters {
        from: query.from,
        to: query.to,
        previous_from: query.previous_from,
        previous_to: query.previous_to,
        sort: query.sort,
    };

    let sales_page = fetch_sales_for_team(&state.db, &caller.user_id, organization_id, team_id, &filters, limit, offset).await?;

    Ok(Json(FetchSalesForTeamResponse {
        team_name: sales_page.team_name,
        sales: sales_page.sales,
        total: sales_page.total,
        total_amount: sales_page.total_amount,
        previous_total: sales_page.previous_totals.map(|totals| totals.total),
        previous_total_amount: sales_page.previous_totals.map(|totals| totals.total_amount),
        page_size: limit,
        next_page: calculate_next_offset_page(page, page_size, sales_page.total),
    }))
}
