use axum::{Extension, Json, extract::State};
use uuid::Uuid;

use crate::{
    errors::AppResult,
    features::{
        auth::auth_types::AuthenticatedUser,
        subscriptions::{
            queries::fetch_organization_subscription::fetch_organization_subscription,
            subscriptions_types::FetchOrganizationSubscriptionResponse,
        },
        validation::validation_types::AppPath,
    },
    state::AppState,
};

// GET /organizations/{organization_id}/subscription, logged-in users only (see subscriptions_routes.rs).
// Says if the organization is open or locked. For every member of the organization, on the website and in the app.
// Answers 200 with { "paymentsEnabled", "isLocked", "details": { "isFree", "lockReason", "locksAt",
// "locksAtReason", "trialEndsAt", "status", "currentPeriodEnd", "cancelAtPeriodEnd" } }.
// `details` is null for everyone except the owner.
// `paymentsEnabled` false: nobody pays for anything, so don't show anything about paying.
// `lockReason`: "payment_needed", "trial_ended", "payment_past_due" or "subscription_ended", null while it is open.
// `locksAt`: when it will lock if nobody pays. Null if nothing is planned, or it is already locked.
// `locksAtReason`: why it will, null exactly when `locksAt` is. "trial" (the owner's own free trial, nothing is wrong),
// "payment_past_due", "subscription_cancelled", or "previous_owner" (open for as long as a previous owner's free trial or
// paid month lasts).
// 404 "organization" if the caller is not a member, or it doesn't exist or is deleted.
// No body, no rate limit (a read, like the other GET endpoints).
pub async fn fetch_organization_subscription_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    AppPath(organization_id): AppPath<Uuid>,
) -> AppResult<Json<FetchOrganizationSubscriptionResponse>> {
    let subscription = fetch_organization_subscription(&state.db, &caller.user_id, organization_id).await?;

    Ok(Json(subscription))
}
