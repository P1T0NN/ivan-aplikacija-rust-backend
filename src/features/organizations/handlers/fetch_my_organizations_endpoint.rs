use axum::{Extension, Json, extract::State};

use crate::{
    errors::AppResult,
    features::{
        auth::auth_types::AuthenticatedUser,
        organizations::{
            organizations_types::{FetchMyOrganizationsQuery, FetchMyOrganizationsResponse},
            queries::fetch_my_organizations::fetch_my_organizations,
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

// GET /organizations?page=1, logged-in users only (see organizations_routes.rs).
// Lists one page of the organizations the caller belongs to, with the caller's role in each, sorted by name,
// with offset pagination: { "organizations": [...], "total", "pageSize", "nextPage", "hasPendingJoinRequest",
// "hasPendingInvitation" }.
// "hasPendingJoinRequest" is true if the caller has asked to join an organization and is still waiting for an answer.
// "hasPendingInvitation" is true if the caller has an invitation they can still accept.
// An empty list if the caller is in no organization. Archived ones appear only for their owner.
// GET has no body, so there is no ValidatedJson: the page comes from the query string and is
// checked by calculate_offset_pagination. AppQuery turns a malformed page into our AppError::BadRequest JSON.
pub async fn fetch_my_organizations_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    AppQuery(query): AppQuery<FetchMyOrganizationsQuery>,
) -> AppResult<Json<FetchMyOrganizationsResponse>> {
    let page = query.page;

    let page_size = PAGINATION_CONFIG.max_page_size;

    let (limit, offset) = match calculate_offset_pagination(page, page_size) {
        Ok((limit, offset)) => (limit, offset),
        Err(error) => return Err(error),
    };

    match fetch_my_organizations(&state.db, caller.user_id, limit, offset).await {
        Ok(my_organizations) => Ok(Json(FetchMyOrganizationsResponse {
            organizations: my_organizations.organizations,
            total: my_organizations.total,
            page_size: limit,
            next_page: calculate_next_offset_page(page, page_size, my_organizations.total),
            has_pending_join_request: my_organizations.has_pending_join_request,
            has_pending_invitation: my_organizations.has_pending_invitation,
        })),
        Err(error) => Err(error.into())
    }
}
