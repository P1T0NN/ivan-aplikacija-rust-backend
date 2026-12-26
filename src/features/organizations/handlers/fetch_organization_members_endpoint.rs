use axum::{Extension, Json, extract::State};
use uuid::Uuid;

use crate::{
    errors::AppResult,
    features::{
        auth::auth_types::AuthenticatedUser,
        organizations::{
            organizations_types::{FetchOrganizationMembersQuery, FetchOrganizationMembersResponse},
            queries::fetch_organization_members::fetch_organization_members,
        },
        pagination::{
            pagination_config::PAGINATION_CONFIG,
            utils::{
                calculate_next_offset_page::calculate_next_offset_page,
                calculate_offset_pagination::calculate_offset_pagination,
            },
        },
        validation::validation_types::{AppPath, ValidatedQuery},
    },
    state::AppState,
};

// GET /organizations/{organization_id}/members?page=1&search=og&sort=name, logged-in users only (see organizations_routes.rs).
// Lists one page of the organization's members with offset pagination. `search` (optional, max 100 characters)
// keeps members whose name or email starts with it, upper/lowercase ignored; `sort` is name (default), newest,
// oldest or role. `total` counts only the members that match the search.
// `hasPendingJoinRequests` / `hasPendingInvitations` say whether the organization has pending join requests /
// open (not expired) invitations, each only when the caller has manage_join_requests / invite_members (else false).
// 400 for an unknown sort value, 422 with a "search" field error if the search is too long.
// 404 if the caller is not a member (outsiders can't tell the organization exists),
// 403 if they are a member without the view_members permission (owners have every permission).
// GET has no body, so there is no ValidatedJson: ValidatedQuery reads the query string and runs its Garde rules;
// the page is checked by calculate_offset_pagination, the same way fetch_users checks it.
// AppPath and ValidatedQuery turn a malformed id or page into our AppError::BadRequest JSON,
// not axum's plain-text rejection (see validation/utils/app_path.rs and validated_query.rs).
pub async fn fetch_organization_members_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    AppPath(organization_id): AppPath<Uuid>,
    ValidatedQuery(query): ValidatedQuery<FetchOrganizationMembersQuery>,
) -> AppResult<Json<FetchOrganizationMembersResponse>> {
    let page = query.page;

    let page_size = PAGINATION_CONFIG.max_page_size;

    let (limit, offset) = match calculate_offset_pagination(page, page_size) {
        Ok((limit, offset)) => (limit, offset),
        Err(error) => return Err(error),
    };

    match fetch_organization_members(
        &state.db,
        &caller.user_id,
        organization_id,
        query.search.as_deref(),
        query.sort,
        limit,
        offset,
    ).await {
        Ok(members_page) => Ok(Json(FetchOrganizationMembersResponse {
            members: members_page.members,
            total: members_page.total,
            page_size: limit,
            next_page: calculate_next_offset_page(page, page_size, members_page.total),
            has_pending_join_requests: members_page.has_pending_join_requests,
            has_pending_invitations: members_page.has_pending_invitations,
        })),
        Err(error) => Err(error.into()),
    }
}
