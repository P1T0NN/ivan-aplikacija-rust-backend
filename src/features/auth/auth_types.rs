use std::{
    sync::{Arc, RwLock},
    time::Instant,
};

use jsonwebtoken::jwk::JwkSet;
use serde::Deserialize;

use crate::features::{auth::auth_config::JWKS_PATH, user::user_types::UserId};

#[derive(Clone)]
pub struct AuthenticatedUser {
    pub user_id: UserId,
    pub role: Option<String>,
}

// The claims Rust reads from a Better Auth JWT, after jsonwebtoken has checked the signature, "exp", "iss" and "aud".
// `sub` is the user id (Better Auth's default). `role` is added by the frontend's jwt plugin (definePayload);
// null or missing for users without a role. Not camelCase on purpose: these names come from the JWT standard
// and Better Auth, not from our frontend JSON.
#[derive(Deserialize)]
pub struct BetterAuthJwtClaims {
    pub sub: String,
    #[serde(default)]
    pub role: Option<String>,
}

// The public keys Better Auth signs JWTs with, fetched from {BETTER_AUTH_URL}/api/auth/jwks and kept in memory.
// Clones share the same cache (Arc), like the rest of AppState.
#[derive(Clone)]
pub struct JwksCache {
    // Better Auth's base URL. Every token's "iss" and "aud" must equal it (the frontend's jwt plugin sets both).
    pub better_auth_url: String,
    pub jwks_url: String,
    // Reuses connections to Better Auth between fetches.
    pub http: reqwest::Client,
    pub state: Arc<RwLock<JwksCacheState>>,
}

#[derive(Default)]
pub struct JwksCacheState {
    // None until the first successful fetch.
    pub keys: Option<JwkSet>,
    // When Rust last tried to fetch the keys (successful or not), for JWKS_REFETCH_COOLDOWN_SECONDS.
    pub last_fetch_attempt: Option<Instant>,
}

impl JwksCache {
    // An empty cache: the keys are fetched on the first request that carries a token.
    pub fn new(better_auth_url: String) -> Self {
        let better_auth_url = better_auth_url.trim_end_matches('/').to_string();
        let jwks_url = format!("{better_auth_url}{JWKS_PATH}");

        Self {
            better_auth_url,
            jwks_url,
            http: reqwest::Client::new(),
            state: Arc::new(RwLock::new(JwksCacheState::default())),
        }
    }

    // A cache that already holds these keys, so nothing is fetched while they cover the token's key id.
    // For tests: they sign tokens with their own key and never need a running Better Auth.
    pub fn with_keys(better_auth_url: String, keys: JwkSet) -> Self {
        let cache = Self::new(better_auth_url);

        if let Ok(mut state) = cache.state.write() {
            state.keys = Some(keys);
            state.last_fetch_attempt = Some(Instant::now());
        }

        cache
    }
}
