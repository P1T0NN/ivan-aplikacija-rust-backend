use axum::{
    extract::{Request, State},
    http::header::AUTHORIZATION,
    middleware::Next,
    response::Response,
};
use subtle::ConstantTimeEq;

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

/// For server-to-server routes (e.g. Better Auth asking Rust to send an email). There is no user session,
/// so the caller proves who it is with `Authorization: Bearer <RUST_API_SECRET>`.
pub async fn require_rust_api_secret(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> AppResult<Response> {
    let header_value = match request.headers().get(AUTHORIZATION) {
        Some(header_value) => header_value,
        None => return Err(AppError::Unauthorized),
    };

    let Ok(header_text) = header_value.to_str() else {
        return Err(AppError::Unauthorized);
    };

    let Some(sent_secret) = header_text.strip_prefix("Bearer ") else {
        return Err(AppError::Unauthorized);
    };

    // Constant-time compare: a normal `==` stops at the first wrong byte, and the time it takes
    // would let an attacker guess the secret one byte at a time.
    let is_secret_correct: bool = sent_secret
        .as_bytes()
        .ct_eq(state.rust_api_secret.as_bytes())
        .into();

    if !is_secret_correct {
        return Err(AppError::Unauthorized);
    }

    Ok(next.run(request).await)
}
