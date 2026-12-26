use axum::http::{HeaderMap, header::AUTHORIZATION};

/// The token from an `Authorization: Bearer <token>` header, or None if the header is missing or not a bearer token.
pub fn bearer_token(headers: &HeaderMap) -> Option<&str> {
    let header_value = headers.get(AUTHORIZATION)?;
    let header_text = header_value.to_str().ok()?;
    let token = header_text.strip_prefix("Bearer ")?.trim();

    if token.is_empty() {
        return None;
    }

    Some(token)
}
