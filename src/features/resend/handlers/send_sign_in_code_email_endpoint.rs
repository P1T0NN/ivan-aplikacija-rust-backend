use axum::{extract::State, http::StatusCode};

use crate::{
    errors::AppResult,
    features::{
        resend::{
            resend_types::SendSignInCodeEmailRequest,
            mutations::send_sign_in_code_email::send_sign_in_code_email,
        },
        validation::validation_types::ValidatedJson,
    },
    state::AppState,
};

/// POST /internal/emails/sign-in-code. Called by the Better Auth server from its emailOTP plugin's
/// `sendVerificationOTP`, never by the app directly.
/// Body: { "email", "code", "expiresInMinutes", "locale"? }. Answers 204 No Content once the email is sent,
/// 422 for a bad body, 500 if Resend fails (so Better Auth tells the app the code was not sent).
/// Protected by `require_rust_api_secret`, so there is no user session and no per-user rate limit here.
/// Nothing here logs the code or the email address.
pub async fn send_sign_in_code_email_endpoint(
    State(state): State<AppState>,
    ValidatedJson(payload): ValidatedJson<SendSignInCodeEmailRequest>,
) -> AppResult<StatusCode> {
    if let Err(error) = send_sign_in_code_email(
        &state.resend,
        &state.resend_from_email,
        &payload.email,
        &payload.code,
        payload.expires_in_minutes,
        payload.locale,
    )
    .await
    {
        return Err(error.into());
    }

    Ok(StatusCode::NO_CONTENT)
}
