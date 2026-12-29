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

// ORGANIZATION ONLY

// Creating organizations is rare, so 10 per user per hour (window is in seconds).
pub const CREATE_ORGANIZATION: RateLimitRule = RateLimitRule {
    name: "create-organization",
    capacity: 10,
    window: 3600,
    cost: 1
};

pub const UPDATE_ORGANIZATION_MEMBER_ROLE: RateLimitRule = RateLimitRule {
    name: "update-organization-member-role",
    capacity: 100,
    window: 60,
    cost: 1
};

pub const REMOVE_ORGANIZATION_MEMBER: RateLimitRule = RateLimitRule {
    name: "remove-organization-member",
    capacity: 100,
    window: 60,
    cost: 1
};

// Transferring ownership is rare, so 10 per user per hour (window is in seconds).
pub const TRANSFER_ORGANIZATION_OWNERSHIP: RateLimitRule = RateLimitRule {
    name: "transfer-organization-ownership",
    capacity: 10,
    window: 3600,
    cost: 1
};

pub const CREATE_TEAM: RateLimitRule = RateLimitRule {
    name: "create-team",
    capacity: 100,
    window: 60,
    cost: 1
};

pub const ADD_TEAM_MEMBER: RateLimitRule = RateLimitRule {
    name: "add-team-member",
    capacity: 100,
    window: 60,
    cost: 1
};

pub const DELETE_TEAM: RateLimitRule = RateLimitRule {
    name: "delete-team",
    capacity: 100,
    window: 60,
    cost: 1
};

pub const UPDATE_TEAM: RateLimitRule = RateLimitRule {
    name: "update-team",
    capacity: 100,
    window: 60,
    cost: 1
};

pub const UPDATE_LEADERBOARD: RateLimitRule = RateLimitRule {
    name: "update-leaderboard",
    capacity: 100,
    window: 60,
    cost: 1
};

pub const MARK_MY_AWARDS_SEEN: RateLimitRule = RateLimitRule {
    name: "mark-my-awards-seen",
    capacity: 100,
    window: 60,
    cost: 1
};

pub const LEAVE_TEAM: RateLimitRule = RateLimitRule {
    name: "leave-team",
    capacity: 100,
    window: 60,
    cost: 1
};

pub const REMOVE_TEAM_MEMBER: RateLimitRule = RateLimitRule {
    name: "remove-team-member",
    capacity: 100,
    window: 60,
    cost: 1
};

pub const TRANSFER_TEAM_LEAD: RateLimitRule = RateLimitRule {
    name: "transfer-team-lead",
    capacity: 100,
    window: 60,
    cost: 1
};

pub const CREATE_ORGANIZATION_ROLE: RateLimitRule = RateLimitRule {
    name: "create-organization-role",
    capacity: 100,
    window: 60,
    cost: 1
};

pub const UPDATE_ORGANIZATION_ROLE: RateLimitRule = RateLimitRule {
    name: "update-organization-role",
    capacity: 100,
    window: 60,
    cost: 1
};

pub const DELETE_ORGANIZATION_ROLE: RateLimitRule = RateLimitRule {
    name: "delete-organization-role",
    capacity: 100,
    window: 60,
    cost: 1
};

// Each invitation sends an email, so this is lower than the other organization rules: 30 per user per hour.
pub const CREATE_ORGANIZATION_INVITATION: RateLimitRule = RateLimitRule {
    name: "create-organization-invitation",
    capacity: 30,
    window: 3600,
    cost: 1
};

// Also slows down anyone trying links at random (the tokens are long enough that guessing can not work anyway).
pub const ACCEPT_ORGANIZATION_INVITATION: RateLimitRule = RateLimitRule {
    name: "accept-organization-invitation",
    capacity: 30,
    window: 60,
    cost: 1
};

// Also slows down anyone guessing join codes (32^8 possible codes, so guessing can not work at this rate).
pub const REQUEST_TO_JOIN_ORGANIZATION: RateLimitRule = RateLimitRule {
    name: "request-to-join-organization",
    capacity: 30,
    window: 3600,
    cost: 1
};

pub const ACCEPT_ORGANIZATION_JOIN_REQUEST: RateLimitRule = RateLimitRule {
    name: "accept-organization-join-request",
    capacity: 100,
    window: 60,
    cost: 1
};

pub const DECLINE_ORGANIZATION_JOIN_REQUEST: RateLimitRule = RateLimitRule {
    name: "decline-organization-join-request",
    capacity: 100,
    window: 60,
    cost: 1
};

// Regenerating the join code is rare (only when it leaks), so 10 per user per hour (window is in seconds).
pub const REGENERATE_ORGANIZATION_JOIN_CODE: RateLimitRule = RateLimitRule {
    name: "regenerate-organization-join-code",
    capacity: 10,
    window: 3600,
    cost: 1
};

// Deleting and restoring an organization are rare, so 10 per user per hour each (window is in seconds).
pub const ARCHIVE_ORGANIZATION: RateLimitRule = RateLimitRule {
    name: "archive-organization",
    capacity: 10,
    window: 3600,
    cost: 1
};

pub const RESTORE_ORGANIZATION: RateLimitRule = RateLimitRule {
    name: "restore-organization",
    capacity: 10,
    window: 3600,
    cost: 1
};

pub const REVOKE_ORGANIZATION_INVITATION: RateLimitRule = RateLimitRule {
    name: "revoke-organization-invitation",
    capacity: 100,
    window: 60,
    cost: 1
};

pub const DECLINE_MY_ORGANIZATION_INVITATION: RateLimitRule = RateLimitRule {
    name: "decline-my-organization-invitation",
    capacity: 100,
    window: 60,
    cost: 1
};

pub const CANCEL_MY_ORGANIZATION_JOIN_REQUEST: RateLimitRule = RateLimitRule {
    name: "cancel-my-organization-join-request",
    capacity: 100,
    window: 60,
    cost: 1
};

pub const UPDATE_ORGANIZATION: RateLimitRule = RateLimitRule {
    name: "update-organization",
    capacity: 100,
    window: 60,
    cost: 1
};

pub const LEAVE_ORGANIZATION: RateLimitRule = RateLimitRule {
    name: "leave-organization",
    capacity: 30,
    window: 3600,
    cost: 1
};

// SALES ONLY

pub const RECORD_SALE: RateLimitRule = RateLimitRule {
    name: "record-sale",
    capacity: 100,
    window: 60,
    cost: 1
};

pub const DELETE_SALE: RateLimitRule = RateLimitRule {
    name: "delete-sale",
    capacity: 100,
    window: 60,
    cost: 1
};

pub const CREATE_SALE_FIELD: RateLimitRule = RateLimitRule {
    name: "create-sale-field",
    capacity: 100,
    window: 60,
    cost: 1
};

pub const UPDATE_SALE_FIELD: RateLimitRule = RateLimitRule {
    name: "update-sale-field",
    capacity: 100,
    window: 60,
    cost: 1
};

pub const DELETE_SALE_FIELD: RateLimitRule = RateLimitRule {
    name: "delete-sale-field",
    capacity: 100,
    window: 60,
    cost: 1
};

pub const REORDER_SALE_FIELDS: RateLimitRule = RateLimitRule {
    name: "reorder-sale-fields",
    capacity: 100,
    window: 60,
    cost: 1
};

// SUBSCRIPTIONS ONLY

// Every call makes a few requests to Stripe, so only 10 per user per minute.
pub const CREATE_CHECKOUT_SESSION: RateLimitRule = RateLimitRule {
    name: "create-checkout-session",
    capacity: 10,
    window: 60,
    cost: 1
};

pub const CREATE_BILLING_PORTAL_SESSION: RateLimitRule = RateLimitRule {
    name: "create-billing-portal-session",
    capacity: 10,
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
// USER ONLY

// Each request sends an email, so only 5 codes per user per hour (window is in seconds).
pub const REQUEST_ACCOUNT_DELETION_CODE: RateLimitRule = RateLimitRule {
    name: "request-account-deletion-code",
    capacity: 5,
    window: 3600,
    cost: 1
};

// Wrong codes are also limited per code (ACCOUNT_DELETION_CODE_MAX_ATTEMPTS); this caps tries across new codes too.
pub const DELETE_USER_ACCOUNT: RateLimitRule = RateLimitRule {
    name: "delete-user-account",
    capacity: 10,
    window: 3600,
    cost: 1
};
