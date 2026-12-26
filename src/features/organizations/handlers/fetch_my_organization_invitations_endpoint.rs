use axum::{Extension, Json, extract::State};

use crate::{
    errors::AppResult,
    features::{
        auth::auth_types::AuthenticatedUser,
        organizations::{
            organizations_types::{FetchMyOrganizationInvitationsQuery, FetchMyOrganizationInvitationsResponse},
            queries::fetch_my_organization_invitations::fetch_my_organization_invitations,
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

// GET /me/invitations?page=1, logged-in users only (see organizations_routes.rs).
// Lists one page of the invitations sent to the caller's email that they can still accept (open, not expired,
// organization not deleted, not already a member), newest first, with offset pagination:
// { "invitations": [...], "total", "pageSize", "nextPage" }.
// GET has no body, so there is no ValidatedJson: the page comes from the query string and is
// checked by calculate_offset_pagination. AppQuery turns a malformed page into our AppError::BadRequest JSON.
pub async fn fetch_my_organization_invitations_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    AppQuery(query): AppQuery<FetchMyOrganizationInvitationsQuery>,
) -> AppResult<Json<FetchMyOrganizationInvitationsResponse>> {
    let page = query.page;

    let page_size = PAGINATION_CONFIG.max_page_size;

    let (limit, offset) = match calculate_offset_pagination(page, page_size) {
        Ok((limit, offset)) => (limit, offset),
        Err(error) => return Err(error),
    };

    match fetch_my_organization_invitations(&state.db, &caller.user_id, limit, offset).await {
        Ok((invitations, total)) => Ok(Json(FetchMyOrganizationInvitationsResponse {
            invitations,
            total,
            page_size: limit,
            next_page: calculate_next_offset_page(page, page_size, total),
        })),
        Err(error) => Err(error.into()),
    }
}
