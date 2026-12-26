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
            queries::fetch_members_not_in_team::fetch_members_not_in_team,
            teams_types::{FetchMembersNotInTeamQuery, FetchMembersNotInTeamResponse},
        },
        validation::validation_types::{AppPath, ValidatedQuery},
    },
    state::AppState,
};

// GET /organizations/{organization_id}/teams/{team_id}/members-not-in-team?page=1&search=og, logged-in users only
// (see teams_routes.rs). Lists one page of the organization's members who are not in the team yet (no emails), by name,
// with offset pagination. For picking who to add. `search` (optional, max 100 characters) keeps members whose
// name starts with it, upper/lowercase ignored. `total` counts only the members that match the search.
// 404 "organization" if the caller is not a member of it,
// 404 "team" if the team is not in this organization or the caller may not see it,
// 403 if the caller is neither the team's lead nor the owner,
// 422 with a "page" field error if the page is below 1, or a "search" one if the search is too long.
// GET has no body, so there is no ValidatedJson: ValidatedQuery reads the query string and runs its Garde rules;
// the page is checked by calculate_offset_pagination.
pub async fn fetch_members_not_in_team_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    AppPath((organization_id, team_id)): AppPath<(Uuid, Uuid)>,
    ValidatedQuery(query): ValidatedQuery<FetchMembersNotInTeamQuery>,
) -> AppResult<Json<FetchMembersNotInTeamResponse>> {
    let page = query.page;
    let page_size = PAGINATION_CONFIG.max_page_size;
    let (limit, offset) = calculate_offset_pagination(page, page_size)?;

    let (members, total) = fetch_members_not_in_team(
        &state.db,
        &caller.user_id,
        organization_id,
        team_id,
        query.search.as_deref(),
        limit,
        offset,
    )
    .await?;

    Ok(Json(FetchMembersNotInTeamResponse {
        members,
        total,
        page_size: limit,
        next_page: calculate_next_offset_page(page, page_size, total),
    }))
}
