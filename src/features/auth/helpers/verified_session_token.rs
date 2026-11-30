use axum::http::HeaderMap;
use base64::{Engine, engine::general_purpose::STANDARD};
use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;

use crate::{
    cookie::utils::{
        decode_cookie_base64_escapes::decode_cookie_base64_escapes, find_cookie::find_cookie,
    },
    features::auth::{auth_config::SESSION_COOKIES, auth_errors::AuthError},
};

/// Verifies Better Auth's `<token>.<signature>` cookie and returns the token.
pub(crate) fn verified_session_token(
    headers: &HeaderMap,
    secret: &str,
) -> Result<Option<String>, AuthError> {
    let raw = match find_cookie(headers, &SESSION_COOKIES) {
        Some(raw) => raw,
        None => return Ok(None),
    };

    let decoded = decode_cookie_base64_escapes(raw);
    let (token, signature) = match decoded.rsplit_once('.') {
        Some(parts) => parts,
        None => return Ok(None),
    };

    // A base64-encoded SHA-256 HMAC has 44 characters and ends in padding.
    if signature.len() != 44 || !signature.ends_with('=') {
        return Ok(None);
    }

    let signature_bytes = match STANDARD.decode(signature) {
        Ok(bytes) => bytes,
        Err(_) => return Ok(None),
    };

    let mut mac = match Hmac::<Sha256>::new_from_slice(secret.as_bytes()) {
        Ok(mac) => mac,
        Err(_) => return Err(AuthError::InvalidSecret),
    };

    mac.update(token.as_bytes());

    if mac.verify_slice(&signature_bytes).is_err() {
        return Ok(None);
    }

    Ok(Some(token.to_owned()))
}
