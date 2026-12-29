use axum::{Extension, extract::State, http::StatusCode};
use uuid::Uuid;

use crate::{
    errors::AppResult,
    features::{
        auth::auth_types::AuthenticatedUser,
        organizations::{
            mutations::transfer_organization_ownership::transfer_organization_ownership,
            organizations_types::TransferOrganizationOwnershipRequest,
        },
        ratelimit::{mutations::consume_ratelimit::consume_ratelimit, ratelimit_config::TRANSFER_ORGANIZATION_OWNERSHIP},
        validation::validation_types::{AppPath, ValidatedJson},
    },
    state::AppState,
};

// POST /organizations/{organization_id}/transfer-ownership, logged-in users only (see organizations_routes.rs).
// Body: { "userId": "..." }. The owner hands ownership to another member of the organization;
// the old owner gets the default role. The rules live in the transfer_organization_ownership mutation.
// If the organization is paid for, the old owner's card is no longer used: the new owner has to pay with their own before
// the paid month ends ("locksAt" in GET /organizations says when).
// 404 "organization" if the caller is not a member, 403 if the caller is not the owner,
// 409 if the caller picks themselves, 404 "member" if the new owner is not a member,
// 409 if the organization changed between the checks and the transfer, 423 if the organization is locked right now.
// ValidatedJson must be the last argument: it reads the request body, and axum allows only one body reader, last.
pub async fn transfer_organization_ownership_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    AppPath(organization_id): AppPath<Uuid>,
    ValidatedJson(payload): ValidatedJson<TransferOrganizationOwnershipRequest>,
) -> AppResult<StatusCode> {
    if let Err(error) = consume_ratelimit(&state, Some(&caller.user_id), TRANSFER_ORGANIZATION_OWNERSHIP).await {
        return Err(error.into());
    }

    transfer_organization_ownership(&state, &caller.user_id, organization_id, &payload.user_id).await?;

    Ok(StatusCode::NO_CONTENT)
}
