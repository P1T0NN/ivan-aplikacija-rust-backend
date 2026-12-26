use resend_rs::Resend;
use sqlx::PgPool;

use crate::features::{
    auth::auth_types::JwksCache,
    background_queue::background_queue_types::BackgroundQueue,
    ratelimit::ratelimit_types::RateLimitCache, uploads::r2_storage::R2Storage,
};

/// Shared by every handler via `State<AppState>`. Clones reuse the pool, cache, and configured R2 client.
#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    /// Better Auth's JWT public keys, fetched once and cached. Checked by `require_authenticated` on every request.
    pub jwks: JwksCache,
    pub ratelimit_cache: RateLimitCache,
    pub background_queue: BackgroundQueue,
    pub r2: Option<R2Storage>,
    /// Resend client. Clones share one HTTP connection pool.
    pub resend: Resend,
    pub resend_from_email: String,
    /// Checked by `require_rust_api_secret` on server-to-server routes.
    pub rust_api_secret: String,
}
