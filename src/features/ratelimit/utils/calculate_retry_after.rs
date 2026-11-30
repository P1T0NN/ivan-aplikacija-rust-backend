use chrono::{ DateTime, Utc };

pub fn calculate_retry_after(now: DateTime<Utc>, expires_at: DateTime<Utc>) -> u64 {
    // We have to use "*" to dereference both expires_at and now, because they give &DateTime<Utc> and we want their values 
    // and to do that we have to dereference with "*". If we left it only like expires_at - now, that wouldn't work because we are subtracting references and not values
    // If in prop it was DateTime<Utc> we wouldn't need to do this.

    // let wait_ms = (*expires_at - *now).num_milliseconds();

    // NOTE: I was wrong. We can actually use DateTime<Utc> without &DateTime<Utc> and value still won't be moved, and then
    // I can simply write expires_at - now here without "*" dereferences. Explained in detail in ratelimit_cache.rs
    let wait_ms = (expires_at - now).num_milliseconds();

    ((wait_ms + 999) / 1000).max(1) as u64
}