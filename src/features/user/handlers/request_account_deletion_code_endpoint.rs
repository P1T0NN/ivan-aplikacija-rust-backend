use axum::{Extension, extract::State, http::StatusCode};

use crate::{
    errors::AppResult,
    features::{
        auth::auth_types::AuthenticatedUser,
        organizations::organizations_config::SUBSCRIPTION_PAYMENTS_ENABLED,
        ratelimit::{mutations::consume_ratelimit::consume_ratelimit, ratelimit_config::REQUEST_ACCOUNT_DELETION_CODE},
        user::{mutations::request_account_deletion_code::request_account_deletion_code, user_types::RequestAccountDeletionCodeRequest},
        validation::validation_types::ValidatedJson,
    },
    state::AppState,
};

// POST /me/account-deletion/code, logged-in users only (see user_routes.rs).
// Body: { "locale"?: "en" } (send {} for English). Emails the caller a 6-digit code to confirm DELETE /me.
// The rules live in the request_account_deletion_code mutation. Answers 204 No Content once the email is sent.
// 409 if the caller still owns an organization (GET /me/owned-organizations lists which) or leads a team,
// 404 "user" if the account no longer exists, 429 when asked too often, 500 if the email could not be sent.
pub async fn request_account_deletion_code_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    ValidatedJson(payload): ValidatedJson<RequestAccountDeletionCodeRequest>,
) -> AppResult<StatusCode> {
    if let Err(error) = consume_ratelimit(&state, Some(&caller.user_id), REQUEST_ACCOUNT_DELETION_CODE).await {
        return Err(error.into());
    }

    request_account_deletion_code(&state, &caller.user_id, payload.locale, SUBSCRIPTION_PAYMENTS_ENABLED).await?;

    Ok(StatusCode::NO_CONTENT)
}
