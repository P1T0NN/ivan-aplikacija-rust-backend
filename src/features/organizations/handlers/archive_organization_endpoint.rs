use axum::{Extension, extract::State, http::StatusCode};
use uuid::Uuid;

use crate::{
    errors::AppResult,
    features::{
        auth::auth_types::AuthenticatedUser,
        organizations::mutations::archive_organization::archive_organization,
        ratelimit::{mutations::consume_ratelimit::consume_ratelimit, ratelimit_config::ARCHIVE_ORGANIZATION},
        validation::validation_types::AppPath,
    },
    state::AppState,
};

// DELETE /organizations/{organization_id}, logged-in users only (see organizations_routes.rs).
// The owner deletes the organization: it is archived and can be restored for 30 days
// (POST /organizations/{organization_id}/restore), then the daily cron deletes it for good.
// The rules live in the archive_organization mutation. Answers 204 No Content.
// 404 "organization" if the caller is not a member or it is already deleted, 403 if the caller is not the owner.
// AppPath turns a malformed id into our JSON 400. No body.
pub async fn archive_organization_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    AppPath(organization_id): AppPath<Uuid>,
) -> AppResult<StatusCode> {
    if let Err(error) = consume_ratelimit(&state, Some(&caller.user_id), ARCHIVE_ORGANIZATION).await {
        return Err(error.into());
    }

    archive_organization(&state, &caller.user_id, organization_id).await?;

    Ok(StatusCode::NO_CONTENT)
}
