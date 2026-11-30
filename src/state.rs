use sqlx::PgPool;

use crate::features::{
    background_queue::background_queue_types::BackgroundQueue,
    ratelimit::ratelimit_types::RateLimitCache, uploads::r2_storage::R2Storage,
};

/// Shared by every handler via `State<AppState>`. Clones reuse the pool, cache, and configured R2 client.
#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub better_auth_secret: String,
    pub ratelimit_cache: RateLimitCache,
    pub background_queue: BackgroundQueue,
    pub r2: Option<R2Storage>,
}
