use axum::{Extension, extract::State, http::StatusCode};
use uuid::Uuid;

use crate::{
    errors::AppResult,
    features::{
        auth::auth_types::AuthenticatedUser,
        organizations::{
            mutations::update_organization::update_organization,
            organizations_types::UpdateOrganizationRequest,
        },
        ratelimit::{mutations::consume_ratelimit::consume_ratelimit, ratelimit_config::UPDATE_ORGANIZATION},
        validation::validation_types::{AppPath, ValidatedJson},
    },
    state::AppState,
};

// PATCH /organizations/{organization_id}, logged-in users only (see organizations_routes.rs).
// Body: { "name": "..." }. Renames the organization (the slug never changes); the rules live in the
// update_organization mutation. Answers 204 No Content.
// 404 "organization" if the caller is not a member (or it is deleted), 403 without edit_organization,
// 422 if the name breaks the naming rules (2 to 57 characters, Latin letters, digits, spaces and hyphens).
// ValidatedJson must be the last argument: it reads the request body, and axum allows only one body reader, last.
pub async fn update_organization_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    AppPath(organization_id): AppPath<Uuid>,
    ValidatedJson(payload): ValidatedJson<UpdateOrganizationRequest>,
) -> AppResult<StatusCode> {
    if let Err(error) = consume_ratelimit(&state, Some(&caller.user_id), UPDATE_ORGANIZATION).await {
        return Err(error.into());
    }

    update_organization(&state.db, &caller.user_id, organization_id, payload.name).await?;

    Ok(StatusCode::NO_CONTENT)
}
