use axum::{Extension, extract::State, http::StatusCode};
use uuid::Uuid;

use crate::{
    errors::AppResult,
    features::{
        auth::auth_types::AuthenticatedUser,
        organizations::mutations::decline_my_organization_invitation::decline_my_organization_invitation,
        ratelimit::{
            mutations::consume_ratelimit::consume_ratelimit, ratelimit_config::DECLINE_MY_ORGANIZATION_INVITATION,
        },
        validation::validation_types::AppPath,
    },
    state::AppState,
};

// POST /me/invitations/{invitation_id}/decline, logged-in users only (see organizations_routes.rs).
// Declines an invitation from the app's "my invitations" list: it is deleted. The rules live in the
// decline_my_organization_invitation mutation. Answers 204 No Content.
// 404 "invitation" if no open invitation with this id was sent to the caller, 409 if it was already accepted.
// AppPath turns a malformed id into our JSON 400. No body.
pub async fn decline_my_organization_invitation_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    AppPath(invitation_id): AppPath<Uuid>,
) -> AppResult<StatusCode> {
    if let Err(error) = consume_ratelimit(&state, Some(&caller.user_id), DECLINE_MY_ORGANIZATION_INVITATION).await {
        return Err(error.into());
    }

    decline_my_organization_invitation(&state.db, &caller.user_id, invitation_id).await?;

    Ok(StatusCode::NO_CONTENT)
}
