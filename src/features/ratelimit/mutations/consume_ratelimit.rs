use crate::{
    state::AppState,
    clock::clock_utils::{ clock_now, duration_in_seconds }, 
    features::ratelimit::{
        rate_limit_errors::RateLimitError, 
        ratelimit_cache::check_ratelimit_cache, 
        ratelimit_types::{ RateLimitCacheEntry, RateLimitRule }, 
        utils::{ check_ratelimit_identity::check_ratelimit_identity, check_ratelimit_scope::check_ratelimit_scope },
    },
    features::user::user_types::UserId,
};

pub async fn consume_ratelimit(
    state: &AppState,
    user_id: Option<&UserId>,
    rule: RateLimitRule,
) -> Result<(), RateLimitError> {
    // All time comes from Rust. SQL only compares and stores these two values.
    let now = clock_now();

    let window = match duration_in_seconds(rule.window) {
        Ok(window) => window,
        Err(e) => return Err(e.into()),
    };

    // End of a NEW window, used only if SQL decides the old window is over (or the bucket is new).
    let window_end = now + window;

    let scope = check_ratelimit_scope(user_id);
    let bucket_key = check_ratelimit_identity(user_id, &scope, &rule.name);

    // NOTE: Explained inside the function why we do not pass &now "&" reference here and it still works in the code here 
    // using it after. For explanation check the file.
    if let Err(error) = check_ratelimit_cache(&state, &bucket_key, now) {
        return Err(error.into());
    }

    // Fixed window: try to spend `cost` tokens from the bucket, in one atomic step (safe when requests arrive at once).
    // - First request for this key: creates the bucket full (`capacity`), spends `cost`, window = `now`..`window_end`.
    // - Existing bucket whose window has ended ("expiresAt" <= `now`): resets to full, spends `cost`,
    //   starts a new window `now`..`window_end`.
    // - Existing bucket still inside its window: just spends `cost` from what is left (no refill).
    // - Only spends if the bucket is not locked and has at least `cost` tokens. Otherwise it changes nothing.
    // Returns the remaining tokens and current window expiry on success. Returns no row on denial.
    let consumed = sqlx::query!(
        r#"
        -- $1 bucketKey, $2 scope, $3 userId, $4 capacity, $5 cost, $6 now, $7 window end
        INSERT INTO "ratelimitBucket" ("bucketKey", "scope", "userId", "tokens", "expiresAt")
        VALUES ($1, $2, $3, $4::int4 - $5::int4, $7::timestamptz)
        ON CONFLICT ("bucketKey") DO UPDATE SET
            "tokens" = CASE WHEN "ratelimitBucket"."expiresAt" <= $6::timestamptz
                            THEN $4::int4 ELSE "ratelimitBucket"."tokens" END - $5::int4,
            "expiresAt" = CASE WHEN "ratelimitBucket"."expiresAt" <= $6::timestamptz
                               THEN $7::timestamptz ELSE "ratelimitBucket"."expiresAt" END
        WHERE ("ratelimitBucket"."lockedUntil" IS NULL OR "ratelimitBucket"."lockedUntil" <= $6::timestamptz)
          AND CASE WHEN "ratelimitBucket"."expiresAt" <= $6::timestamptz
                   THEN $4::int4 ELSE "ratelimitBucket"."tokens" END >= $5::int4
        RETURNING "tokens", "expiresAt"
        "#,
        // 0.as_str() has to go here so we can access String which is inside a tuple struct RateLimitBucketKey.
        // ALTERNATIVE: It is to just put String as type for bucket_key, but I prefer code readibility and ease of mind to understand what is going on.
        // If we just put String as type on bucket_key: String, this would be just bucket_key, .... without 0.as_str()
        bucket_key.0.as_str(), scope as _, user_id as _, rule.capacity, rule.cost, now, window_end
    )
    .fetch_optional(&state.db)
    .await?;

    if let Some(row) = consumed {
        let remaining_tokens = row.tokens;
        let expires_at = row.expiresAt;

        let ratelimit_entry: RateLimitCacheEntry = RateLimitCacheEntry { 
            expires_at: expires_at,
        };

        if remaining_tokens == 0 {
            if let Ok(mut cache) = state.ratelimit_cache.lock() {
                cache.insert(bucket_key, ratelimit_entry);
            }
        }
    
        return Ok(());
    }

    // Denied. Read when the lockout ends (empty if not locked) and when the current window ends.
    // Changes nothing. Returns no row if the bucket does not exist.
    let bucket = sqlx::query!(
        r#"
        -- $1 bucketKey
        SELECT "lockedUntil", "expiresAt"
        FROM "ratelimitBucket"
        WHERE "bucketKey" = $1
        "#,
        // 0.as_str() has to go here so we can access String which is inside a tuple struct RateLimitBucketKey.
        // ALTERNATIVE: It is to just put String as type for bucket_key, but I prefer code readibility and ease of mind to understand what is going on.
        // If we just put String as type on bucket_key: String, this would be just bucket_key, .... without 0.as_str()
        bucket_key.0.as_str()
    )
    .fetch_optional(&state.db)
    .await?;

    // shortcut: no row means the sweep deleted it between the two queries; a 1 s wait is close enough.
    let bucket = match bucket {
        Some(bucket) => bucket,
        None => return Err(RateLimitError::RateLimited { retry_after_secs: 1 }),
    };                              

    // The user can retry when BOTH the lockout and the window are over, so wait for the later one.
    let retry_at = match bucket.lockedUntil {
        Some(locked_until) => locked_until.max(bucket.expiresAt),
        None => bucket.expiresAt,
    };

    // Round up to whole seconds (999 ms → 1 s), and never tell the client to wait 0 s.
    let wait_ms = (retry_at - now).num_milliseconds();
    let retry_after_secs = ((wait_ms + 999) / 1000).max(1) as u64;

    // SYSTEM DESIGN: This goes again here because:
    // A cache miss can reach PostgreSQL after a restart or on another server process.
    // If PostgreSQL denies the bucket, cache its retry deadline in this process.
    // Later requests for the same bucket can skip the rate-limit SQL until that deadline.
    if let Ok(mut cache) = state.ratelimit_cache.lock() {
        cache.insert(bucket_key, RateLimitCacheEntry { expires_at: retry_at });
    }

    Err(RateLimitError::RateLimited { retry_after_secs })
}
