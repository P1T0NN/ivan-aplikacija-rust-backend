use axum::http::HeaderMap;

use crate::{
    features::auth::{auth_errors::AuthError, helpers::get_session_user::get_session_user},
    features::user::user_types::UserId,
    state::AppState,
};

/// Returns the logged-in user's ID when the request has a valid Better Auth JWT (`Authorization: Bearer`).
pub async fn get_session_user_id(
    headers: &HeaderMap,
    state: &AppState,
) -> Result<Option<UserId>, AuthError> {
    let user = get_session_user(headers, state).await?;
    Ok(user.map(|user| user.user_id))
}
