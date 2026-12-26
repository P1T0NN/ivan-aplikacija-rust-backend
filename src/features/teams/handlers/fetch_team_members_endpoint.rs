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
            queries::fetch_team_members::fetch_team_members,
            teams_types::{FetchTeamMembersQuery, FetchTeamMembersResponse},
        },
        validation::validation_types::{AppPath, ValidatedQuery},
    },
    state::AppState,
};

// GET /organizations/{organization_id}/teams/{team_id}/members?page=1&search=og, logged-in users only (see teams_routes.rs).
// Lists one page of the team's members (no emails), the lead first and then by name, with offset pagination.
// `search` (optional, max 100 characters) keeps members whose name starts with it, upper/lowercase ignored.
// `total` counts only the members that match the search.
// The caller must be in the team or have the view_all_teams permission (the owner always has it).
// `canManageTeam` says whether the caller may manage the team: true for its lead and the owner, the same on every page
// and for every search.
// 404 "organization" if the caller is not a member of it,
// 404 "team" if the team is not in this organization or the caller may not see it,
// 422 with a "page" field error if the page is below 1, or a "search" one if the search is too long.
// GET has no body, so there is no ValidatedJson: ValidatedQuery reads the query string and runs its Garde rules;
// the page is checked by calculate_offset_pagination.
// AppPath and ValidatedQuery turn a malformed id or page into our AppError::BadRequest JSON.
pub async fn fetch_team_members_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    AppPath((organization_id, team_id)): AppPath<(Uuid, Uuid)>,
    ValidatedQuery(query): ValidatedQuery<FetchTeamMembersQuery>,
) -> AppResult<Json<FetchTeamMembersResponse>> {
    let page = query.page;
    let page_size = PAGINATION_CONFIG.max_page_size;
    let (limit, offset) = calculate_offset_pagination(page, page_size)?;

    let members_page = fetch_team_members(
        &state.db,
        &caller.user_id,
        organization_id,
        team_id,
        query.search.as_deref(),
        limit,
        offset,
    )
    .await?;

    Ok(Json(FetchTeamMembersResponse {
        members: members_page.members,
        total: members_page.total,
        page_size: limit,
        next_page: calculate_next_offset_page(page, page_size, members_page.total),
        can_manage_team: members_page.can_manage_team,
    }))
}
