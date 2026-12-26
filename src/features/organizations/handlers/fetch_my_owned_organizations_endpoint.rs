use axum::{Extension, Json, extract::State};

use crate::{
    errors::AppResult,
    features::{
        auth::auth_types::AuthenticatedUser,
        organizations::{
            organizations_types::FetchMyOwnedOrganizationsResponse,
            queries::fetch_my_owned_organizations::fetch_my_owned_organizations,
        },
    },
    state::AppState,
};

// GET /me/owned-organizations, logged-in users only (see organizations_routes.rs).
// Lists every organization the caller owns, archived ones included, without paging: the "Delete account" screen
// calls it first. Active ones ("isArchived": false) must be transferred or deleted before asking for a code;
// archived ones ("isArchived": true) don't block, but the app should warn that they will be deleted for good too.
// The account can be deleted when no active organization is listed. No query string.
pub async fn fetch_my_owned_organizations_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
) -> AppResult<Json<FetchMyOwnedOrganizationsResponse>> {
    match fetch_my_owned_organizations(&state.db, &caller.user_id).await {
        Ok(organizations) => Ok(Json(FetchMyOwnedOrganizationsResponse { organizations })),
        Err(error) => Err(error.into()),
    }
}
