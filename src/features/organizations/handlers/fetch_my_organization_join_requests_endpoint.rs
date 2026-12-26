use axum::{Extension, Json, extract::State};

use crate::{
    errors::AppResult,
    features::{
        auth::auth_types::AuthenticatedUser,
        organizations::{
            organizations_types::{FetchMyOrganizationJoinRequestsQuery, FetchMyOrganizationJoinRequestsResponse},
            queries::fetch_my_organization_join_requests::fetch_my_organization_join_requests,
        },
        pagination::{
            pagination_config::PAGINATION_CONFIG,
            utils::{
                calculate_next_offset_page::calculate_next_offset_page,
                calculate_offset_pagination::calculate_offset_pagination,
            },
        },
        validation::validation_types::AppQuery,
    },
    state::AppState,
};

// GET /me/join-requests?page=1, logged-in users only (see organizations_routes.rs).
// Lists one page of the caller's own join requests (pending, accepted and declined) with their status, newest first,
// with offset pagination: { "joinRequests": [...], "total", "pageSize", "nextPage" }.
// GET has no body, so there is no ValidatedJson: the page comes from the query string and is
// checked by calculate_offset_pagination. AppQuery turns a malformed page into our AppError::BadRequest JSON.
pub async fn fetch_my_organization_join_requests_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    AppQuery(query): AppQuery<FetchMyOrganizationJoinRequestsQuery>,
) -> AppResult<Json<FetchMyOrganizationJoinRequestsResponse>> {
    let page = query.page;

    let page_size = PAGINATION_CONFIG.max_page_size;

    let (limit, offset) = match calculate_offset_pagination(page, page_size) {
        Ok((limit, offset)) => (limit, offset),
        Err(error) => return Err(error),
    };

    match fetch_my_organization_join_requests(&state.db, &caller.user_id, limit, offset).await {
        Ok((join_requests, total)) => Ok(Json(FetchMyOrganizationJoinRequestsResponse {
            join_requests,
            total,
            page_size: limit,
            next_page: calculate_next_offset_page(page, page_size, total),
        })),
        Err(error) => Err(error.into()),
    }
}
