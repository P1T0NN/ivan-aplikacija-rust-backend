use axum::{
    extract::{Request, State},
    middleware::Next,
    response::Response,
};

use crate::{
    errors::{AppError, AppResult},
    features::auth::{
        auth_types::AuthenticatedUser,
        helpers::{get_session_user::get_session_user, is_admin::is_admin},
    },
    state::AppState,
};

pub async fn require_authenticated(
    State(state): State<AppState>,
    mut request: Request,
    next: Next,
) -> AppResult<Response> {
    let user = match get_session_user(request.headers(), &state).await {
        Ok(Some(user)) => user,
        Ok(None) => return Err(AppError::Unauthorized),
        Err(error) => return Err(error.into()),
    };

    request.extensions_mut().insert(user);
    Ok(next.run(request).await)
}

/// Apply after `require_authenticated` so the request carries the verified user and role.
pub async fn require_admin(request: Request, next: Next) -> AppResult<Response> {
    let caller = match request.extensions().get::<AuthenticatedUser>() {
        Some(caller) => caller,
        None => return Err(AppError::Unauthorized),
    };

    if !is_admin(caller.role.as_deref()) {
        return Err(AppError::Forbidden);
    }

    Ok(next.run(request).await)
}
