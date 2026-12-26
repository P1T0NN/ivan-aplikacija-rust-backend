// Better Auth serves the public keys that sign its JWTs here, under BETTER_AUTH_URL.
pub const JWKS_PATH: &str = "/api/auth/jwks";

// A token whose key id ("kid") is not in the cached keys makes Rust fetch the keys again (Better Auth rotated them).
// At most once per this many seconds, so tokens with made-up key ids can't make Rust call Better Auth on every request.
pub const JWKS_REFETCH_COOLDOWN_SECONDS: u64 = 30;

