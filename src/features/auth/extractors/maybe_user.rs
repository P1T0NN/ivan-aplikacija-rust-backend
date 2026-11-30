use axum::{extract::FromRequestParts, http::request::Parts};

use crate::{
    errors::AppError, features::auth::helpers::get_session_user_id::get_session_user_id,
    state::AppState,
};

/// The logged-in user's id, if the request has a valid Better Auth session. Use it as a handler parameter:
/// `MaybeUser(user_id): MaybeUser` gives `user_id: Option<String>`. `None` = not logged in (not an error).
pub struct MaybeUser(pub Option<String>);

// Tells axum how to build a `MaybeUser` from an incoming request. axum runs this before the handler body;
// if it returns `Err`, the handler never runs and the client gets that error (only on a database failure).
impl FromRequestParts<AppState> for MaybeUser {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        match get_session_user_id(&parts.headers, state).await {
            Ok(user_id) => Ok(MaybeUser(user_id)),
            Err(e) => Err(e.into()),
        }
    }
}
