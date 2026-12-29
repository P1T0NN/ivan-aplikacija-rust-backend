use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    clock::clock_utils::clock_now,
    features::{
        organizations::{
            helpers::check_organization_membership_even_if_locked::check_organization_membership_even_if_locked,
            organizations_config::SUBSCRIPTION_PAYMENTS_ENABLED,
        },
        subscriptions::{
            helpers::get_organization_subscription::get_organization_subscription,
            subscriptions_errors::SubscriptionError,
            subscriptions_types::{FetchOrganizationSubscriptionResponse, SubscriptionDetails},
            utils::get_subscription_access::get_subscription_access,
        },
        user::user_types::UserId,
    },
};

// Says if an organization is open or locked, for any member of it.
// Only the owner also gets `details`: why it is or will be locked, the trial and the subscription. Everyone else gets None there,
// because paying is between the owner and us.
// NotAMember if the caller is not a member (or the organization is archived).
pub async fn fetch_organization_subscription(
    db: &PgPool,
    caller_id: &UserId,
    organization_id: Uuid,
) -> Result<FetchOrganizationSubscriptionResponse, SubscriptionError> {
    // 1. The caller must be a member. Works while it is locked: this is how the app finds out.
    let caller_membership = check_organization_membership_even_if_locked(db, caller_id, organization_id).await?;

    // 2. Read the subscription and decide if the organization is open.
    let subscription = get_organization_subscription(db, organization_id).await?;
    let access = get_subscription_access(&subscription, SUBSCRIPTION_PAYMENTS_ENABLED, clock_now());

    // 3. The details are only for the owner. The Stripe ids are never sent to anyone.
    let details = if caller_membership.is_owner {
        Some(SubscriptionDetails {
            is_free: subscription.is_free,
            lock_reason: access.lock_reason,
            locks_at: access.locks_at,
            locks_at_reason: access.locks_at_reason,
            trial_ends_at: subscription.trial_ends_at,
            status: subscription.status,
            current_period_end: subscription.current_period_end,
            cancel_at_period_end: subscription.cancel_at_period_end,
        })
    } else {
        None
    };

    Ok(FetchOrganizationSubscriptionResponse {
        payments_enabled: SUBSCRIPTION_PAYMENTS_ENABLED,
        is_locked: access.lock_reason.is_some(),
        details,
    })
}
