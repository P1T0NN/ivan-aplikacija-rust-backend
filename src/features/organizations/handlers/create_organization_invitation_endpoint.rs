use axum::{Extension, extract::State, http::StatusCode};
use uuid::Uuid;

use crate::{
    errors::AppResult,
    features::{
        auth::auth_types::AuthenticatedUser,
        organizations::{
            mutations::create_organization_invitation::create_organization_invitation,
            organizations_types::CreateOrganizationInvitationRequest,
        },
        ratelimit::{mutations::consume_ratelimit::consume_ratelimit, ratelimit_config::CREATE_ORGANIZATION_INVITATION},
        validation::validation_types::{AppPath, ValidatedJson},
    },
    state::AppState,
};

// POST /organizations/{organization_id}/invitations, logged-in users only (see organizations_routes.rs).
// Body: { "email": "...", "locale"?: "en" }. If the email belongs to a platform user who is not a member yet,
// they get an invitation email; the rules live in the create_organization_invitation mutation.
// Answers 202 Accepted with an empty body in every case after those checks, whether or not the email has an
// account, so nobody can use this to find out which emails are registered. The frontend should say something like
// "If this email has an account, an invitation is on its way."
// 500 if the invitation could not be saved for sending, so the inviter knows to try again.
// 404 "organization" if the caller is not a member, 403 without invite_members,
// 409 if a member of this organization already uses that email, 422 if the email is not a valid address.
// ValidatedJson must be the last argument: it reads the request body, and axum allows only one body reader, last.
pub async fn create_organization_invitation_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    AppPath(organization_id): AppPath<Uuid>,
    ValidatedJson(payload): ValidatedJson<CreateOrganizationInvitationRequest>,
) -> AppResult<StatusCode> {
    if let Err(error) = consume_ratelimit(&state, Some(&caller.user_id), CREATE_ORGANIZATION_INVITATION).await {
        return Err(error.into());
    }

    // `caller.user_id` and `payload.email` are given away (moved): they go into the job that sends the invitation,
    // and nothing below uses them anymore.
    create_organization_invitation(
        &state.db,
        &state.jobs,
        caller.user_id,
        organization_id,
        payload.email,
        payload.locale,
    )
    .await?;

    Ok(StatusCode::ACCEPTED)
}
