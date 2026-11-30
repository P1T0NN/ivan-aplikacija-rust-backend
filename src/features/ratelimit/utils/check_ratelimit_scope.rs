use crate::{
    features::ratelimit::ratelimit_types::RateLimitScope
};

pub fn check_ratelimit_scope(user_id: &Option<String>) -> RateLimitScope {
    if user_id.is_some() {
        RateLimitScope::USER
    } else {
        RateLimitScope::GLOBAL
    }
}