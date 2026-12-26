// Signs test JWTs the way Better Auth's jwt plugin does (EdDSA / Ed25519, "kid" in the header,
// "iss" and "aud" set to the Better Auth URL), and gives a JwksCache that already holds the matching public key,
// so tests never need a running Better Auth.
// The key pair below was generated only for these tests (`openssl genpkey -algorithm ed25519`). It signs nothing real.
#![allow(dead_code)]

use jsonwebtoken::{Algorithm, EncodingKey, Header, encode, jwk::JwkSet};
use rust_starting_template::features::auth::auth_types::JwksCache;
use serde_json::{Value, json};

pub const TEST_BETTER_AUTH_URL: &str = "http://better-auth.test";
pub const TEST_KID: &str = "test-key";

const TEST_PRIVATE_KEY_PEM: &str = "-----BEGIN PRIVATE KEY-----
MC4CAQAwBQYDK2VwBCIEIGMBgo/U5l6nldiamu4IbY4TLAGdQvYoPW27t5oUFwZb
-----END PRIVATE KEY-----
";
// The public half of TEST_PRIVATE_KEY_PEM: the raw 32-byte Ed25519 key, base64url without padding (the JWK "x").
const TEST_PUBLIC_KEY_X: &str = "r9VskBNyCgHr13XJ0v5WinKEuiYe5lv2Gyvms1h4kBw";

/// A cache holding the test public key under TEST_KID. Fetching (for any other kid) goes to a closed port and fails.
pub fn test_jwks_cache() -> JwksCache {
    let keys: JwkSet = serde_json::from_value(json!({
        "keys": [{ "kty": "OKP", "crv": "Ed25519", "x": TEST_PUBLIC_KEY_X, "kid": TEST_KID, "alg": "EdDSA" }]
    }))
    .unwrap();

    let mut cache = JwksCache::with_keys(TEST_BETTER_AUTH_URL.into(), keys);
    cache.jwks_url = "http://127.0.0.1:1/api/auth/jwks".into();
    cache
}

/// Claims like Better Auth's: the user id in "sub", the role, valid for an hour.
pub fn claims_for(user_id: &str, role: Option<&str>) -> Value {
    json!({
        "sub": user_id,
        "role": role,
        "iss": TEST_BETTER_AUTH_URL,
        "aud": TEST_BETTER_AUTH_URL,
        "iat": now(),
        "exp": now() + 3600,
    })
}

/// Signs any claims with the test key, with this kid in the header.
pub fn sign_with_kid(claims: &Value, kid: &str) -> String {
    let mut header = Header::new(Algorithm::EdDSA);
    header.kid = Some(kid.into());
    let key = EncodingKey::from_ed_pem(TEST_PRIVATE_KEY_PEM.as_bytes()).unwrap();
    encode(&header, claims, &key).unwrap()
}

/// Signs any claims with the test key under TEST_KID.
pub fn sign(claims: &Value) -> String {
    sign_with_kid(claims, TEST_KID)
}

/// A valid token for this user and role.
pub fn token_for(user_id: &str, role: Option<&str>) -> String {
    sign(&claims_for(user_id, role))
}

pub fn now() -> u64 {
    jsonwebtoken::get_current_timestamp()
}
