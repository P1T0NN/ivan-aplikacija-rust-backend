use crate::{
    features::ratelimit::ratelimit_types::{
        RateLimitScope,
        RateLimitBucketKey
    },
    features::user::user_types::UserId
};

pub fn check_ratelimit_identity(
    user_id: Option<&UserId>, 
    scope: &RateLimitScope,
    rule_name: &'static str
) -> RateLimitBucketKey {
    match &user_id {
        Some(id) => RateLimitBucketKey(format!("{:?}:{}:{}", scope, id.0, rule_name)),
        None =>  RateLimitBucketKey(format!("{:?}:browse:0", scope))
    }
}