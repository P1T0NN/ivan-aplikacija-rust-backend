use chrono::{ DateTime, Utc };

use crate::{
    clock::clock_utils::clock_now, features::ratelimit::{
        rate_limit_errors::RateLimitError, ratelimit_types::{
            RateLimitBucketKey, RateLimitCache,
        }, utils::calculate_retry_after::calculate_retry_after
    }, state::AppState
};

pub fn check_ratelimit_cache(
     state: &AppState,
     bucket_key: &RateLimitBucketKey,
     // Explained below why I dont pass "&" to DateTime<Utc> here, so I do not repeat myself
     now: DateTime<Utc>
) -> Result<(), RateLimitError> {
    match state.ratelimit_cache.lock() {
        Ok(mut cache) => match cache.get(bucket_key) {
            Some(entry) if entry.expires_at > now => {
                // FOR MY UNDERSTANDING: Even tho I do not need to pass here &now and &entry.expires_at "References" to now and entry.expires_at
                // I still defined in calculate_retry_after that I want borrow, because maybe in future I might now know and want to call this
                // at the top of the file where my now and entry will be reused in the same code scope. It is also correct to not pass "&" here
                // and write in calculate_retry_after DateTime<Utc> without &DateTime<Utc>, but I choose not to just for the future cases.

                // let retry_after_secs = calculate_retry_after(&now, &entry_expires_at);
                
                // NOTE: Actually I was wrong above. Do not delete my thoughts up. It is to understand deeply how Rust works for myself. Why was I wrong?
                // Because DateTime<Utc> actually implemented Copy so when we pass now and entry.expires_at here, values won't move because of that Copy
                // and then in calculate_retry_after I can put in props types DateTime<Utc> without &DateTime<Utc> and I wont have to use *expires_at - *now dereference
                // in there then.
                let retry_after_secs = calculate_retry_after(now, entry.expires_at);
                
                Err(RateLimitError::RateLimited { retry_after_secs })
            }
            Some(_) => {
                cache.remove(bucket_key);
                Ok(())
            }
            None => Ok(())
        },
        Err(_) => Ok(()),
    }
}

pub fn remove_expired_ratelimit_entries_from_cache(
    cache: &RateLimitCache
) {
    // We do not need to use match cache.lock() here because we have nothing to put in Err arm. So if let reads cleaner.
    // With match, my Ok arm would be the same, but Err would be Err(_) => {}
    if let Ok(mut cache) = cache.lock() {
        let now = clock_now();

        cache.retain(|_, entry| entry.expires_at > now);
    }
}