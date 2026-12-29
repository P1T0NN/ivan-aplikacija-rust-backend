use axum::{Extension, Json, extract::State};
use uuid::Uuid;

use crate::{
    errors::AppResult,
    features::{
        auth::auth_types::AuthenticatedUser,
        organizations::{
            mutations::accept_my_organization_invitation::accept_my_organization_invitation,
            organizations_types::AcceptOrganizationInvitationResponse,
        },
        ratelimit::{mutations::consume_ratelimit::consume_ratelimit, ratelimit_config::ACCEPT_ORGANIZATION_INVITATION},
        validation::validation_types::AppPath,
    },
    state::AppState,
};

// POST /me/invitations/{invitation_id}/accept, logged-in users only (see organizations_routes.rs).
// Accepts an invitation from the app's "my invitations" list (GET /me/invitations), by its id. This is the only way
// to accept an invitation: the invitation email has no link, it tells the user to come here.
// Answers 200 OK with { "organizationId": "..." }.
// 404 "invitation" if there is no invitation with this id, 404 "organization" if the organization was deleted,
// 403 if it was sent to a different email, 409 if it was already accepted, has expired, or the caller is already a member,
// 423 if the organization is locked right now.
// AppPath turns a malformed id into our JSON 400. No body.
pub async fn accept_my_organization_invitation_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    AppPath(invitation_id): AppPath<Uuid>,
) -> AppResult<Json<AcceptOrganizationInvitationResponse>> {
    if let Err(error) = consume_ratelimit(&state, Some(&caller.user_id), ACCEPT_ORGANIZATION_INVITATION).await {
        return Err(error.into());
    }

    let organization_id = accept_my_organization_invitation(&state.db, &caller.user_id, invitation_id).await?;

    Ok(Json(AcceptOrganizationInvitationResponse { organization_id }))
}
