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
        teams::{
            queries::fetch_organization_teams::fetch_organization_teams,
            teams_types::{FetchOrganizationTeamsQuery, FetchOrganizationTeamsResponse},
        },
        validation::validation_types::{AppPath, AppQuery},
    },
    state::AppState,
};

// GET /organizations/{organization_id}/teams?page=1, logged-in users only (see teams_routes.rs).
// Lists one page of the organization's teams by name, with offset pagination. Any member of the organization may call it:
// with the view_all_teams permission (the owner always has it) they get every team, without it only the teams they are in.
// `total` and `nextPage` count only the teams they may see.
// 404 "organization" if the caller is not a member, 422 with a "page" field error if the page is below 1.
// GET has no body, so there is no ValidatedJson: the page comes from the query string and is
// checked by calculate_offset_pagination.
// AppPath and AppQuery turn a malformed id or page into our AppError::BadRequest JSON.
pub async fn fetch_organization_teams_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    AppPath(organization_id): AppPath<Uuid>,
    AppQuery(query): AppQuery<FetchOrganizationTeamsQuery>,
) -> AppResult<Json<FetchOrganizationTeamsResponse>> {
    let page = query.page;
    let page_size = PAGINATION_CONFIG.max_page_size;
    let (limit, offset) = calculate_offset_pagination(page, page_size)?;

    let (teams, total) = fetch_organization_teams(&state.db, &caller.user_id, organization_id, limit, offset).await?;

    Ok(Json(FetchOrganizationTeamsResponse {
        teams,
        total,
        page_size: limit,
        next_page: calculate_next_offset_page(page, page_size, total),
    }))
}
