use axum::http::HeaderMap;

use crate::{
    clock::clock_utils::clock_now,
    features::auth::{
        auth_errors::AuthError, auth_types::AuthenticatedUser,
        helpers::verified_session_token::verified_session_token,
    },
    state::AppState,
};

/// Returns the user and current role for a valid, unexpired Better Auth session.
pub async fn get_session_user(
    headers: &HeaderMap,
    state: &AppState,
) -> Result<Option<AuthenticatedUser>, AuthError> {
    let token = match verified_session_token(headers, &state.better_auth_secret)? {
        Some(token) => token,
        None => return Ok(None),
    };

    // Reads the user ID and current role for an unexpired session, or returns no row if the session or user is missing.
    // shortcut: JSON keeps the role optional on schemas awaiting the Better Auth Admin plugin migration.
    let user = sqlx::query_as!(
        AuthenticatedUser,
        r#"
        SELECT u."id" AS "user_id!", to_jsonb(u)->>'role' AS "role?"
        FROM "session" AS s
        JOIN "user" AS u ON u."id" = s."user_id"
        WHERE s."token" = $1 AND s."expires_at" > $2
        "#,
        token.as_str(),
        clock_now().naive_utc()
    )
    .fetch_optional(&state.db)
    .await?;

    Ok(user)
}
