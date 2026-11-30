use axum::http::HeaderMap;

use crate::{
    features::auth::{auth_errors::AuthError, helpers::get_session_user::get_session_user},
    state::AppState,
};

/// Returns the logged-in user's ID when the request has a valid Better Auth session.
pub async fn get_session_user_id(
    headers: &HeaderMap,
    state: &AppState,
) -> Result<Option<String>, AuthError> {
    let user = get_session_user(headers, state).await?;
    Ok(user.map(|user| user.user_id))
}
