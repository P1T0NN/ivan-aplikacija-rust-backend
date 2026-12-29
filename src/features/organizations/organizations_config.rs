// How long an organization invitation stays valid. After that, accepting it fails with InvitationExpired,
// and inviting the same email again renews it (and sends a new email).
pub const ORGANIZATION_INVITATION_EXPIRES_IN_DAYS: i64 = 7;

// How long an archived (deleted) organization can still be restored by its owner.
// After that, the daily cron (crons.rs) deletes it and all its data for good.
// i32 because the SQL passes it to Postgres make_interval(days => ...), which takes an integer.
pub const ORGANIZATION_RESTORE_WINDOW_IN_DAYS: i32 = 30;

// Turns paying for organizations on or off.
// false: everything is free. Creating an organization never involves Stripe, and nothing checks for a subscription.
// true: every new organization needs a free trial or its own monthly subscription. A user gets one trial, for the first
// organization they create, and pays for every other one.
// Organizations created while this was false stay free ("organization"."isFree"), until a platform admin changes that.
// In production, keep it false until "Before going live" of "Stripe subscriptions" in docs/TODO.md is done.
pub const SUBSCRIPTION_PAYMENTS_ENABLED: bool = true;

// How long the free trial of an organization lasts.
pub const ORGANIZATION_TRIAL_IN_DAYS: i64 = 14;

// How long an organization still works after a payment fails (for example an expired card), so the owner has time to fix
// it. The owner sees a warning meanwhile. After that the organization is locked until it is paid for.
pub const ORGANIZATION_PAYMENT_GRACE_IN_DAYS: i64 = 3;
