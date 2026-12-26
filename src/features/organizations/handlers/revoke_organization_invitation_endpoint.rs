use axum::{Extension, extract::State, http::StatusCode};
use uuid::Uuid;

use crate::{
    errors::AppResult,
    features::{
        auth::auth_types::AuthenticatedUser,
        organizations::mutations::revoke_organization_invitation::revoke_organization_invitation,
        ratelimit::{mutations::consume_ratelimit::consume_ratelimit, ratelimit_config::REVOKE_ORGANIZATION_INVITATION},
        validation::validation_types::AppPath,
    },
    state::AppState,
};

// DELETE /organizations/{organization_id}/invitations/{invitation_id}, logged-in users only (see organizations_routes.rs).
// Cancels a pending invitation; it disappears from the invited user's list. The rules live in the revoke_organization_invitation
// mutation. Answers 204 No Content.
// 404 "organization" if the caller is not a member, 403 without invite_members,
// 404 "invitation" if this organization has no invitation with this id, 409 if it was already accepted.
// The path has two parts, read in order as the tuple (organization id, invitation id).
// AppPath turns a malformed id into our JSON 400. No body.
pub async fn revoke_organization_invitation_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    AppPath((organization_id, invitation_id)): AppPath<(Uuid, Uuid)>,
) -> AppResult<StatusCode> {
    if let Err(error) = consume_ratelimit(&state, Some(&caller.user_id), REVOKE_ORGANIZATION_INVITATION).await {
        return Err(error.into());
    }

    revoke_organization_invitation(&state.db, &caller.user_id, organization_id, invitation_id).await?;

    Ok(StatusCode::NO_CONTENT)
}
