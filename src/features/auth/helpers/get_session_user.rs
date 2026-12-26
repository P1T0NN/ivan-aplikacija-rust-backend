use axum::http::HeaderMap;
use jsonwebtoken::{Algorithm, Validation, decode, decode_header};

use crate::{
    features::auth::{
        auth_errors::AuthError,
        auth_types::{AuthenticatedUser, BetterAuthJwtClaims},
        helpers::{bearer_token::bearer_token, find_jwt_decoding_key::find_jwt_decoding_key},
    },
    features::user::user_types::UserId,
    state::AppState,
};

/// Returns the user and role from a valid Better Auth JWT in `Authorization: Bearer <token>`.
/// The token is checked offline, without the database: its EdDSA signature against Better Auth's public keys,
/// that it has not expired ("exp"), and that "iss" and "aud" both equal BETTER_AUTH_URL.
/// Ok(None) for a missing, malformed, expired or wrongly signed token (not logged in).
/// JwksFetch only if Better Auth's keys are needed and can't be fetched.
/// SYSTEM DESIGN: a sign-out, ban or role change reaches Rust only when the token expires (the frontend keeps
/// its lifetime short, RUST_API_JWT_LIFETIME_SECONDS). See the jwt plugin in the frontend's auth.ts.
pub async fn get_session_user(
    headers: &HeaderMap,
    state: &AppState,
) -> Result<Option<AuthenticatedUser>, AuthError> {
    let Some(token) = bearer_token(headers) else {
        return Ok(None);
    };

    // The header says which key signed the token ("kid"). Reading it does not trust the token yet.
    let Ok(header) = decode_header(token) else {
        return Ok(None);
    };

    let Some(kid) = header.kid else {
        return Ok(None);
    };

    let Some(decoding_key) = find_jwt_decoding_key(&state.jwks, &kid).await? else {
        return Ok(None);
    };

    // Only EdDSA is accepted (a token can't pick a weaker algorithm), "exp" is required and checked
    // (60 seconds of leeway for clock differences, jsonwebtoken's default), and "iss" and "aud" must match.
    let mut validation = Validation::new(Algorithm::EdDSA);
    validation.set_issuer(&[&state.jwks.better_auth_url]);
    validation.set_audience(&[&state.jwks.better_auth_url]);
    validation.set_required_spec_claims(&["exp", "iss", "aud", "sub"]);

    let Ok(token_data) = decode::<BetterAuthJwtClaims>(token, &decoding_key, &validation) else {
        return Ok(None);
    };

    Ok(Some(AuthenticatedUser {
        user_id: UserId(token_data.claims.sub),
        role: token_data.claims.role,
    }))
}
