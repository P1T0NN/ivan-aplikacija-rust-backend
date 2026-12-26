use std::time::{Duration, Instant};

use jsonwebtoken::DecodingKey;

use crate::features::auth::{
    auth_config::JWKS_REFETCH_COOLDOWN_SECONDS, auth_errors::AuthError, auth_types::JwksCache,
    helpers::fetch_jwks::fetch_jwks,
};

/// The public key with this key id ("kid" in the token's header), from the cached keys.
/// If the cache doesn't have it, the keys are fetched again (Better Auth may have rotated them), but at most once
/// per JWKS_REFETCH_COOLDOWN_SECONDS. Ok(None) if no key has this id: the token can't be trusted.
/// JwksFetch if a needed fetch fails.
/// The cache lock is never held while fetching, so other requests aren't blocked by a slow Better Auth.
/// A key id that exists but holds a key jsonwebtoken can't use counts as missing.
pub async fn find_jwt_decoding_key(cache: &JwksCache, kid: &str) -> Result<Option<DecodingKey>, AuthError> {
    // 1. Look in the cached keys.
    // A poisoned lock (another thread panicked while holding it) still holds usable keys, so it is read anyway.
    let cached_key = {
        let state = match cache.state.read() {
            Ok(state) => state,
            Err(poisoned) => poisoned.into_inner(),
        };

        state
            .keys
            .as_ref()
            .and_then(|keys| keys.find(kid))
            .and_then(|jwk| DecodingKey::from_jwk(jwk).ok())
    };

    if cached_key.is_some() {
        return Ok(cached_key);
    }

    // 2. Not cached: fetch again unless a fetch was tried less than JWKS_REFETCH_COOLDOWN_SECONDS ago.
    // The attempt time is set before fetching, so requests arriving meanwhile don't start a second fetch.
    let cooldown = Duration::from_secs(JWKS_REFETCH_COOLDOWN_SECONDS);
    let may_fetch = {
        let mut state = match cache.state.write() {
            Ok(state) => state,
            Err(poisoned) => poisoned.into_inner(),
        };

        let fetched_recently = state
            .last_fetch_attempt
            .is_some_and(|last_attempt| last_attempt.elapsed() < cooldown);

        if !fetched_recently {
            state.last_fetch_attempt = Some(Instant::now());
        }

        !fetched_recently
    };

    if !may_fetch {
        return Ok(None);
    }

    let keys = fetch_jwks(cache).await?;
    let fetched_key = keys.find(kid).and_then(|jwk| DecodingKey::from_jwk(jwk).ok());

    match cache.state.write() {
        Ok(mut state) => state.keys = Some(keys),
        Err(poisoned) => poisoned.into_inner().keys = Some(keys),
    }

    Ok(fetched_key)
}

