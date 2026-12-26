use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};
use chrono::{DateTime, Utc};

use crate::features::user::user_types::UserId;

#[derive(Debug, sqlx::Type)]
// Quotes are part of the name: sqlx looks it up like unquoted SQL, which Postgres would lowercase.
#[sqlx(type_name = "\"ratelimitScope\"", rename_all = "lowercase")]
pub enum RateLimitScope {
    GLOBAL,
    TARGET,
    USER
}

#[derive(Debug, PartialEq, Eq, Hash)]
pub struct RateLimitBucketKey(pub String);

pub enum RateLimitIdentity {
    User(UserId),
    Anonymous {
        ip_address: String,
        fingerprint: String
    }
}

#[derive(Debug, sqlx::FromRow)]
#[sqlx(rename_all = "camelCase")]
pub struct RateLimitBucket {
    pub bucket_key: RateLimitBucketKey,
    pub scope: RateLimitScope,
    pub user_id: Option<UserId>,
    pub tokens: i32,
    pub locked_until: Option<DateTime<Utc>>,
    pub expires_at: DateTime<Utc>
}

#[derive(Debug)]
pub struct RateLimitRule {
    pub name: &'static str,
    pub capacity: i32,
    pub cost: i32,
    pub window: i32
}

pub struct RateLimitSubject {
    pub bucket_key: RateLimitBucketKey,
    pub scope: RateLimitScope,
    pub user_id: Option<UserId>
}

#[derive(Debug, Clone)]
pub struct RateLimitCacheEntry {
    pub expires_at: DateTime<Utc>,
}
// Arc used here for sharing one instance globally and Mutex for updating/locking and handling concurrency
pub type RateLimitCache = Arc<Mutex<HashMap<RateLimitBucketKey, RateLimitCacheEntry>>>;
