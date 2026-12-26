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
            queries::fetch_sales_for_member::fetch_sales_for_member,
            sales_types::{FetchSalesForMemberQuery, FetchSalesForMemberResponse, MemberSalesFilters},
        },
        user::user_types::UserId,
        validation::validation_types::{AppPath, AppQuery},
    },
    state::AppState,
};

// GET /organizations/{organization_id}/members/{user_id}/sales?page=1, logged-in users only (see sales_routes.rs).
// Lists one page of the sales a member recorded in this organization, with offset pagination.
// Optional: `from` and `to` (recorded at or after / before this moment, like 2026-12-01T00:00:00Z), `teamId`, and
// `sort`: "newest" (default), "oldest", "highest_amount" or "lowest_amount".
// Also optional, but only together: `previousFrom` and `previousTo`, an earlier period to compare with.
// `previousTotal` and `previousTotalAmount` are its totals, with the same filters. Without it both are null.
// Everyone may read their own; another member's needs the view_member_sales permission (the owner always has it).
// Answers 200 with { "memberName", "sales": [{ "id", "amount", "teamId", "teamName", "fields": [{ "name", "value" }], "createdAt", "canDelete" }],
// "total", "totalAmount",
// "previousTotal", "previousTotalAmount",
// "teams": [{ "id", "name" }], "pageSize", "nextPage" }. `total` and `totalAmount` cover every sale that matches the
// filters; `teams` is every team the member has sales for, and `memberName` their name, whatever the filters are.
// 400 if a date, the team id or the sort is malformed,
// 404 "organization" if the caller is not a member of it, 403 if they lack the permission,
// 404 "member" if that user is not a member of this organization, 422 with a "page" field error if the page is below 1,
// 422 with a "to" field error if `to` is not after `from`, or they are more than 366 days apart,
// 422 with a "previousTo" field error for the same two mistakes in the earlier period, and with a "previousFrom" or
// "previousTo" field error if that one is missing.
// No body, no rate limit (a read, like the other GET endpoints).
pub async fn fetch_sales_for_member_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    AppPath((organization_id, member_user_id)): AppPath<(Uuid, UserId)>,
    AppQuery(query): AppQuery<FetchSalesForMemberQuery>,
) -> AppResult<Json<FetchSalesForMemberResponse>> {
    let page = query.page;
    let page_size = PAGINATION_CONFIG.max_page_size;
    let (limit, offset) = calculate_offset_pagination(page, page_size)?;

    let filters = MemberSalesFilters {
        from: query.from,
        to: query.to,
        previous_from: query.previous_from,
        previous_to: query.previous_to,
        team_id: query.team_id,
        sort: query.sort,
    };

    let sales_page = fetch_sales_for_member(
        &state.db,
        &caller.user_id,
        organization_id,
        &member_user_id,
        &filters,
        limit,
        offset,
    )
    .await?;

    Ok(Json(FetchSalesForMemberResponse {
        member_name: sales_page.member_name,
        sales: sales_page.sales,
        total: sales_page.total,
        total_amount: sales_page.total_amount,
        previous_total: sales_page.previous_totals.map(|totals| totals.total),
        previous_total_amount: sales_page.previous_totals.map(|totals| totals.total_amount),
        teams: sales_page.teams,
        page_size: limit,
        next_page: calculate_next_offset_page(page, page_size, sales_page.total),
    }))
}
