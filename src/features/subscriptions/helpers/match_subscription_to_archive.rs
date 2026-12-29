use crate::features::stripe::{
    stripe_client::StripeClient,
    stripe_errors::StripeError,
    stripe_types::{StripeSubscription, SubscriptionStatus},
};

// Saved on the subscription in Stripe when WE cancelled it (almost always because its organization was archived). Without it, restoring
// would also turn on a subscription that the owner had cancelled themselves.
const CANCELLED_BY_ARCHIVE: &str = "cancelledByArchive";

// Makes the payments in Stripe fit the organization: nobody keeps paying for an archived (deleted) one, and restoring it
// turns the payments back on. Only calls Stripe if something has to change, so running it again does nothing.
// - Archived and paid for: cancelled at the end of the month that is already paid. Until then a restore can undo it.
// - Archived and not paid for (a payment failed): cancelled right away, so Stripe stops trying the card. A restore can't
//   undo that: the owner pays again.
// - Not archived, and we had cancelled it: turned back on.
// `must_stop`: the organization is archived, or this is the subscription of a previous owner (after a transfer), which is
// treated the same and never turned back on.
// Returns the subscription as it is in Stripe now.
pub async fn match_subscription_to_archive(
    stripe: &StripeClient,
    subscription: StripeSubscription,
    must_stop: bool,
) -> Result<StripeSubscription, StripeError> {
    let path = format!("/v1/subscriptions/{}", subscription.id);
    let metadata_field = format!("metadata[{CANCELLED_BY_ARCHIVE}]");

    if !must_stop {
        let is_cancelled_by_us = subscription.metadata.contains_key(CANCELLED_BY_ARCHIVE);

        if is_cancelled_by_us && subscription.status.is_running() {
            // An empty value removes the note.
            return stripe.post(&path, &[("cancel_at_period_end", "false"), (metadata_field.as_str(), "")]).await;
        }

        return Ok(subscription);
    }

    match subscription.status {
        SubscriptionStatus::Active | SubscriptionStatus::Trialing => {
            if subscription.is_cancelled_at_period_end() {
                return Ok(subscription);
            }

            stripe.post(&path, &[("cancel_at_period_end", "true"), (metadata_field.as_str(), "true")]).await
        }
        SubscriptionStatus::PastDue | SubscriptionStatus::Unpaid | SubscriptionStatus::Paused => {
            stripe.delete(&path).await
        }
        // Nothing is running. If a first payment still succeeds later, the webhook brings us here again.
        SubscriptionStatus::Canceled | SubscriptionStatus::Incomplete | SubscriptionStatus::IncompleteExpired => {
            Ok(subscription)
        }
    }
}
