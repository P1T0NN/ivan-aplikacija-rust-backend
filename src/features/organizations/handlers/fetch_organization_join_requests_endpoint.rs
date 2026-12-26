use axum::{Extension, Json, extract::State};
use uuid::Uuid;

use crate::{
    errors::AppResult,
    features::{
        auth::auth_types::AuthenticatedUser,
        organizations::{
            organizations_types::{FetchOrganizationJoinRequestsQuery, FetchOrganizationJoinRequestsResponse},
            queries::fetch_organization_join_requests::fetch_organization_join_requests,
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

// GET /organizations/{organization_id}/join-requests?page=1, logged-in users only (see organizations_routes.rs).
// Lists one page of the organization's pending join requests, oldest first, with offset pagination.
// 404 if the caller is not a member (outsiders can't tell the organization exists), 403 without manage_join_requests.
// GET has no body, so there is no ValidatedJson: the page comes from the query string and is
// checked by calculate_offset_pagination.
// AppPath and AppQuery turn a malformed id or page into our AppError::BadRequest JSON.
pub async fn fetch_organization_join_requests_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    AppPath(organization_id): AppPath<Uuid>,
    AppQuery(query): AppQuery<FetchOrganizationJoinRequestsQuery>,
) -> AppResult<Json<FetchOrganizationJoinRequestsResponse>> {
    let page = query.page;

    let page_size = PAGINATION_CONFIG.max_page_size;

    let (limit, offset) = match calculate_offset_pagination(page, page_size) {
        Ok((limit, offset)) => (limit, offset),
        Err(error) => return Err(error),
    };

    match fetch_organization_join_requests(&state.db, &caller.user_id, organization_id, limit, offset).await {
        Ok((join_requests, total)) => Ok(Json(FetchOrganizationJoinRequestsResponse {
            join_requests,
            total,
            page_size: limit,
            next_page: calculate_next_offset_page(page, page_size, total),
        })),
        Err(error) => Err(error.into()),
    }
}
