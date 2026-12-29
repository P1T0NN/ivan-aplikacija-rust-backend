use resend_rs::Resend;
use sqlx::PgPool;

use crate::features::{
    auth::auth_types::JwksCache,
    background_queue::background_queue_types::BackgroundQueue,
    jobs::jobs_types::JobQueue,
    ratelimit::ratelimit_types::RateLimitCache, stripe::stripe_client::StripeClient, uploads::r2_storage::R2Storage,
};

/// Shared by every handler via `State<AppState>`. Clones reuse the pool, cache, and configured R2 client.
#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    /// Better Auth's JWT public keys, fetched once and cached. Checked by `require_authenticated` on every request.
    pub jwks: JwksCache,
    pub ratelimit_cache: RateLimitCache,
    /// In memory, for work that may be lost (`fire_and_forget`).
    pub background_queue: BackgroundQueue,
    /// Saved in Postgres, for work that must survive a restart and be retried (`enqueue_job`).
    /// Must be a clone of the queue given to `run_worker`: a separate one would not wake the worker.
    pub jobs: JobQueue,
    pub r2: Option<R2Storage>,
    /// Resend client. Clones share one HTTP connection pool.
    pub resend: Resend,
    pub resend_from_email: String,
    /// None if a Stripe variable is missing in .env, which is only allowed while payments are off.
    pub stripe: Option<StripeClient>,
    /// Checked by `require_rust_api_secret` on server-to-server routes.
    pub rust_api_secret: String,
}
