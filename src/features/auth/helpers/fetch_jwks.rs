use jsonwebtoken::jwk::JwkSet;

use crate::features::auth::{auth_errors::AuthError, auth_types::JwksCache};

/// Downloads Better Auth's public keys from {BETTER_AUTH_URL}/api/auth/jwks.
/// JwksFetch if Better Auth can't be reached, answers with an error status, or sends something that is not a key set.
pub async fn fetch_jwks(cache: &JwksCache) -> Result<JwkSet, AuthError> {
    let keys = cache
        .http
        .get(&cache.jwks_url)
        .send()
        .await?
        .error_for_status()?
        .json::<JwkSet>()
        .await?;

    Ok(keys)
}
