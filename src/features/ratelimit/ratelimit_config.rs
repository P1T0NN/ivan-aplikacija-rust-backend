use crate::features::ratelimit::ratelimit_types::RateLimitRule;

// AFFILIATE ONLY

pub const CREATE_AFFILIATE: RateLimitRule = RateLimitRule {
    name: "create-affiliate",
    capacity: 100,
    window: 60,
    cost: 1
};

pub const DELETE_AFFILIATE: RateLimitRule = RateLimitRule {
    name: "delete-affiliate",
    capacity: 100,
    window: 60,
    cost: 1
};

pub const UPDATE_AFFILIATE_STATUS: RateLimitRule = RateLimitRule {
    name: "update-affiliate-status",
    capacity: 100,
    window: 60,
    cost: 1
};

// NEWSLETTER ONLY

pub const SUBSCRIBE_TO_NEWSLETTER: RateLimitRule = RateLimitRule {
    name: "subscribe-to-newsletter",
    capacity: 100,
    window: 60,
    cost: 1
};

pub const UNSUBSCRIBE_TO_NEWSLETTER: RateLimitRule = RateLimitRule {
    name: "unsubscribe-to-newsletter",
    capacity: 100,
    window: 60,
    cost: 1
};