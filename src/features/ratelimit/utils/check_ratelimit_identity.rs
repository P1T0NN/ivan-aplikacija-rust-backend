use crate::{
    features::ratelimit::ratelimit_types::{
        RateLimitScope,
        RateLimitBucketKey
    }
};

pub fn check_ratelimit_identity(
    user_id: &Option<String>, 
    scope: &RateLimitScope,
    rule_name: &'static str
) -> RateLimitBucketKey {
    match &user_id {
        Some(id) => RateLimitBucketKey(format!("{:?}:{}:{}", scope, id, rule_name)),
        None =>  RateLimitBucketKey(format!("{:?}:browse:0", scope))
    }
}