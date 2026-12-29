use axum::{Extension, extract::State, http::StatusCode};

use crate::{
    errors::AppResult,
    features::{
        auth::auth_types::AuthenticatedUser,
        organizations::organizations_config::SUBSCRIPTION_PAYMENTS_ENABLED,
        ratelimit::{mutations::consume_ratelimit::consume_ratelimit, ratelimit_config::DELETE_USER_ACCOUNT},
        user::{mutations::delete_user_account::delete_user_account, user_types::DeleteUserAccountRequest},
        validation::validation_types::ValidatedJson,
    },
    state::AppState,
};

// DELETE /me, logged-in users only (see user_routes.rs).
// Body: { "code": "004271" }, the code from POST /me/account-deletion/code. Permanently deletes the caller's
// account and everything that belongs to it, including the archived organizations they own (deleted for good);
// the rules live in the delete_user_account mutation.
// Answers 204 No Content. The app should then sign out (Better Auth's signOut) and clear its local state:
// the account's sessions are already gone, but a JWT it still holds works until it expires.
// 422 on "code" if it is not 6 digits, wrong, expired, or after too many wrong codes,
// 409 if the caller owns an organization or leads a team, 429 when tried too often.
pub async fn delete_user_account_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    ValidatedJson(payload): ValidatedJson<DeleteUserAccountRequest>,
) -> AppResult<StatusCode> {
    if let Err(error) = consume_ratelimit(&state, Some(&caller.user_id), DELETE_USER_ACCOUNT).await {
        return Err(error.into());
    }

    // `state.background_queue` is given away (moved): the mutation hands it to fire_and_forget,
    // and nothing below uses it anymore. `state.db` is only borrowed.
    delete_user_account(
        &state.db,
        state.background_queue,
        &caller.user_id,
        &payload.code,
        SUBSCRIPTION_PAYMENTS_ENABLED,
    )
    .await?;

    Ok(StatusCode::NO_CONTENT)
}
