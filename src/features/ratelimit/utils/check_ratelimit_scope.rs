use crate::{
    features::ratelimit::ratelimit_types::RateLimitScope,
    features::user::user_types::UserId
};

pub fn check_ratelimit_scope(user_id: Option<&UserId>) -> RateLimitScope {
    if user_id.is_some() {
        RateLimitScope::USER
    } else {
        RateLimitScope::GLOBAL
    }
}