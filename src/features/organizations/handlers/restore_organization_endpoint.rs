use axum::{Extension, extract::State, http::StatusCode};
use uuid::Uuid;

use crate::{
    errors::AppResult,
    features::{
        auth::auth_types::AuthenticatedUser,
        organizations::mutations::restore_organization::restore_organization,
        ratelimit::{mutations::consume_ratelimit::consume_ratelimit, ratelimit_config::RESTORE_ORGANIZATION},
        validation::validation_types::AppPath,
    },
    state::AppState,
};

// POST /organizations/{organization_id}/restore, logged-in users only (see organizations_routes.rs).
// The owner restores a deleted (archived) organization within 30 days; it becomes exactly as it was.
// The frontend shows the Restore button on the archived item of GET /organizations ("archivedAt" is not null).
// The rules live in the restore_organization mutation. Answers 204 No Content.
// 404 "organization" if the caller is not its owner, 409 if it is not deleted or the restore period has ended.
// AppPath turns a malformed id into our JSON 400. No body.
pub async fn restore_organization_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    AppPath(organization_id): AppPath<Uuid>,
) -> AppResult<StatusCode> {
    if let Err(error) = consume_ratelimit(&state, Some(&caller.user_id), RESTORE_ORGANIZATION).await {
        return Err(error.into());
    }

    restore_organization(&state, &caller.user_id, organization_id).await?;

    Ok(StatusCode::NO_CONTENT)
}
