use axum::{Extension, Json, extract::State};
use uuid::Uuid;

use crate::{
    errors::AppResult,
    features::{
        auth::auth_types::AuthenticatedUser,
        organizations::{
            organizations_types::{FetchOrganizationRolesQuery, FetchOrganizationRolesResponse},
            queries::fetch_organization_roles::fetch_organization_roles,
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

// GET /organizations/{organization_id}/roles?page=1, logged-in users only (see organizations_routes.rs).
// Lists one page of the organization's roles (brief info, no permissions), with offset pagination:
// the owner role first, then the default role, then custom roles by name.
// 404 if the caller is not a member (outsiders can't tell the organization exists). Any member may call it.
// GET has no body, so there is no ValidatedJson: the page comes from the query string and is
// checked by calculate_offset_pagination.
// AppPath and AppQuery turn a malformed id or page into our AppError::BadRequest JSON.
pub async fn fetch_organization_roles_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    AppPath(organization_id): AppPath<Uuid>,
    AppQuery(query): AppQuery<FetchOrganizationRolesQuery>,
) -> AppResult<Json<FetchOrganizationRolesResponse>> {
    let page = query.page;

    let page_size = PAGINATION_CONFIG.max_page_size;

    let (limit, offset) = match calculate_offset_pagination(page, page_size) {
        Ok((limit, offset)) => (limit, offset),
        Err(error) => return Err(error),
    };

    match fetch_organization_roles(&state.db, organization_id, caller.user_id, limit, offset).await {
        Ok((roles, total)) => Ok(Json(FetchOrganizationRolesResponse {
            roles,
            total,
            page_size: limit,
            next_page: calculate_next_offset_page(page, page_size, total),
        })),
        Err(error) => Err(error.into()),
    }
}
