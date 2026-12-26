use axum::{Extension, Json, extract::State};
use uuid::Uuid;

use crate::{
    errors::AppResult,
    features::{
        auth::auth_types::AuthenticatedUser,
        organizations::{
            organizations_types::OrganizationDetails, queries::fetch_organization::fetch_organization,
        },
        validation::validation_types::AppPath,
    },
    state::AppState,
};

// GET /organizations/{organization_id}, logged-in users only (see organizations_routes.rs).
// Reads one organization and the caller's role and permissions in it; the rules live in the fetch_organization query.
// Answers 200 OK with { "id", "name", "slug", "currency", "timeZone", "createdAt", "roleId", "roleName", "isOwner",
// "permissions" }.
// 404 "organization" if the caller is not a member, or it doesn't exist or is deleted.
// AppPath turns a malformed id into our JSON 400. No body, no rate limit (a read, like the other GET endpoints).
pub async fn fetch_organization_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    AppPath(organization_id): AppPath<Uuid>,
) -> AppResult<Json<OrganizationDetails>> {
    let organization = fetch_organization(&state.db, &caller.user_id, organization_id).await?;

    Ok(Json(organization))
}
