use std::sync::Arc;

use crate::features::ratelimit::{
    ratelimit_cache::remove_expired_ratelimit_entries_from_cache,
    ratelimit_types::RateLimitCache,
};

pub fn spawn_tasks(ratelimit_cache: &RateLimitCache) {
    // Clone the Arc handle so the cleanup task shares the same map as request handlers.
    // This only increments the reference count, regardless of how many entries are cached.
    // So no optimizations in future are needed here, do not worry about this.
    // I could've have used ratelimit_cache.clone() as well, but they do the same thing
    // I just used Arc::clone to remove that stigma about .clone() and panicking when someone sees it
    let ratelimit_cache_for_cleanup = Arc::clone(ratelimit_cache);

    tokio::spawn(async move {
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(60)).await;
            remove_expired_ratelimit_entries_from_cache(&ratelimit_cache_for_cleanup);
        }
    });
}
