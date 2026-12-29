use std::time::Duration;

// The keys and the price id are not here but in .env (StripeConfig in env_config.rs), because they are secret or differ
// between test mode and live mode.

pub const STRIPE_API_URL: &str = "https://api.stripe.com";

// Stripe changes its answers from version to version. Sending this keeps them the same as when this code was written,
// whatever version the Stripe account uses. Before changing it, read https://docs.stripe.com/changelog.
pub const STRIPE_API_VERSION: &str = "2026-12-16.endive";

// How long to wait for Stripe, so a request that hangs doesn't hang ours too.
pub const STRIPE_TIMEOUT: Duration = Duration::from_secs(20);

// Stripe refuses a trial that ends in less than 48 hours. One more, because its clock can differ from ours a little.
pub const SHORTEST_STRIPE_TRIAL_IN_HOURS: i64 = 49;

// How old a webhook's signature may be. 5 minutes, the same as in Stripe's own libraries. When Stripe sends an event again,
// it signs it again, so late events still work.
pub const STRIPE_SIGNATURE_MAX_AGE_IN_SECONDS: u64 = 5 * 60;
