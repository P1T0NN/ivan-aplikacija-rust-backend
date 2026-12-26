use axum::{extract::FromRequestParts, http::request::Parts};

use crate::{
    errors::AppError,
    features::{auth::helpers::get_session_user_id::get_session_user_id, user::user_types::UserId},
    state::AppState,
};

/// The logged-in user's id, if the request has a valid Better Auth JWT (`Authorization: Bearer`). Use it as a handler parameter:
/// `MaybeUser(user_id): MaybeUser` gives `user_id: Option<UserId>`. `None` = not logged in (not an error).
pub struct MaybeUser(pub Option<UserId>);

// Tells axum how to build a `MaybeUser` from an incoming request. axum runs this before the handler body;
// if it returns `Err`, the handler never runs and the client gets that error (only if Better Auth's keys can't be fetched).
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
