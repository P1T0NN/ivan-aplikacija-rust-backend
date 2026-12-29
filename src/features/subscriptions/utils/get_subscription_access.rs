use chrono::{DateTime, TimeDelta, Utc};

use crate::features::{
    organizations::organizations_config::ORGANIZATION_PAYMENT_GRACE_IN_DAYS,
    stripe::stripe_types::SubscriptionStatus,
    subscriptions::subscriptions_types::{LockReason, LocksAtReason, OrganizationSubscription, SubscriptionAccess},
};

// The one rule that decides if an organization is open or locked. Everything that needs to know asks this function.
// Only compares values, it never reads the database. `payments_enabled` is SUBSCRIPTION_PAYMENTS_ENABLED, passed in so
// the tests can check both.
// `lock_reason`: None means open. `locks_at`: when an open organization will lock if nobody pays, None if nothing is
// planned (or it is already locked). `locks_at_reason`: why it will lock, None exactly when `locks_at` is None.
pub fn get_subscription_access(
    subscription: &OrganizationSubscription,
    payments_enabled: bool,
    now: DateTime<Utc>,
) -> SubscriptionAccess {
    // 1. Nobody has to pay for it.
    if !payments_enabled || subscription.is_free {
        return SubscriptionAccess { lock_reason: None, locks_at: None, locks_at_reason: None };
    }

    // 2. What the subscription says. Open: returns right away. Not paid for: the reason to lock it.
    let lock_reason = match subscription.status {
        // Paid for. If the owner cancelled, it stays open until the end of the month they already paid for.
        Some(SubscriptionStatus::Active | SubscriptionStatus::Trialing) => {
            let locks_at = if subscription.cancel_at_period_end { subscription.current_period_end } else { None };

            return SubscriptionAccess {
                lock_reason: None,
                locks_at,
                locks_at_reason: locks_at.map(|_| LocksAtReason::SubscriptionCancelled),
            };
        }
        // A failed payment still gets a few days before it locks.
        Some(SubscriptionStatus::PastDue) => {
            let grace = TimeDelta::days(ORGANIZATION_PAYMENT_GRACE_IN_DAYS);

            if let Some(past_due_since) = subscription.past_due_since
                && past_due_since + grace > now
            {
                return SubscriptionAccess {
                    lock_reason: None,
                    locks_at: Some(past_due_since + grace),
                    locks_at_reason: Some(LocksAtReason::PaymentPastDue),
                };
            }

            LockReason::PaymentPastDue
        }
        Some(SubscriptionStatus::Unpaid) => LockReason::PaymentPastDue,
        Some(SubscriptionStatus::Canceled | SubscriptionStatus::Paused) => LockReason::SubscriptionEnded,
        // Nobody ever paid: the first payment didn't succeed, or was never started.
        Some(SubscriptionStatus::Incomplete | SubscriptionStatus::IncompleteExpired) | None => {
            if subscription.trial_ends_at.is_some() { LockReason::TrialEnded } else { LockReason::PaymentNeeded }
        }
    };

    // 3. Not paid for, but its free trial is still running, or the time that is left from a previous owner.
    if let Some(trial_ends_at) = subscription.trial_ends_at
        && trial_ends_at > now
    {
        let reason = if subscription.is_owners_trial { LocksAtReason::Trial } else { LocksAtReason::PreviousOwner };

        return SubscriptionAccess {
            lock_reason: None,
            locks_at: Some(trial_ends_at),
            locks_at_reason: Some(reason),
        };
    }

    // 4. Locked.
    SubscriptionAccess { lock_reason: Some(lock_reason), locks_at: None, locks_at_reason: None }
}
