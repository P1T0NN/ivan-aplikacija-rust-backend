use axum::{Extension, Json, extract::State};
use uuid::Uuid;

use crate::{
    errors::AppResult,
    features::{
        auth::auth_types::AuthenticatedUser,
        organizations::{
            organizations_types::OrganizationMemberDetails,
            queries::fetch_organization_member::fetch_organization_member,
        },
        user::user_types::UserId,
        validation::validation_types::AppPath,
    },
    state::AppState,
};

// GET /organizations/{organization_id}/members/{user_id}, logged-in users only (see organizations_routes.rs).
// Reads one member of the organization; the rules live in the fetch_organization_member query.
// Answers 200 OK with { "userId", "name", "email", "image", "roleId", "roleName", "isOwner", "joinedAt",
// "canChangeRole", "canTransferOwnership", "canRemove", "canLeave", "canViewSales" }: the same fields as one item of
// GET /organizations/{organization_id}/members, plus what the caller may do to this member.
// 404 "organization" if the caller is not a member (or it doesn't exist or is deleted),
// 403 if the caller's role lacks view_members, 404 "member" if that user is not a member of this organization.
// The path has two parts, read in order as the tuple (organization id, user id of the member).
// AppPath turns a malformed id into our JSON 400. No body, no rate limit (a read, like the other GET endpoints).
pub async fn fetch_organization_member_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    AppPath((organization_id, member_user_id)): AppPath<(Uuid, UserId)>,
) -> AppResult<Json<OrganizationMemberDetails>> {
    let member = fetch_organization_member(&state.db, &caller.user_id, organization_id, &member_user_id).await?;

    Ok(Json(member))
}
