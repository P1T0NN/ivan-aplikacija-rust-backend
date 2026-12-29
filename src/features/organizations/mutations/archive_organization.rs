use uuid::Uuid;

use crate::{
    clock::clock_utils::clock_now,
    features::{
        audit_logs::mutations::record_audit_event::record_audit_event,
        background_queue::utils::fire_and_forget::fire_and_forget,
        organizations::{
            helpers::check_organization_membership_even_if_locked::check_organization_membership_even_if_locked,
            organizations_errors::OrganizationError,
        },
        subscriptions::helpers::enqueue_subscription_sync::enqueue_subscription_sync,
        user::user_types::UserId,
    },
    state::AppState,
};

// The owner deletes the organization. It is archived, not removed: for ORGANIZATION_RESTORE_WINDOW_IN_DAYS days
// the owner can restore it (restore_organization), and nobody can read or change anything in it meanwhile.
// After that the daily cron deletes it with all its data (delete_expired_archived_organizations).
// If it is paid for, the payments stop: a job cancels the subscription at the end of the month that is already paid.
// NotAMember if the caller is not a member (or it is already archived), InsufficientRole if the caller is not the owner.
// Records an "organization.archived" audit event after the change.
pub async fn archive_organization(
    state: &AppState,
    caller_id: &UserId,
    organization_id: Uuid,
) -> Result<(), OrganizationError> {
    // 1. Only the owner may delete the organization. No permission gives this: an owner role can't be shared.
    // Also while it is locked: an owner who doesn't want to pay must be able to delete it.
    let caller_membership = check_organization_membership_even_if_locked(&state.db, caller_id, organization_id).await?;

    if !caller_membership.is_owner {
        return Err(OrganizationError::InsufficientRole);
    }

    // 2. Archive it, and save the job that stops its payments. In one transaction, so an owner never keeps paying for an
    // organization they deleted because the job got lost.
    let mut transaction = state.db.begin().await?;

    // Sets the organization's "archivedAt" to now, but only if it is not archived yet. Changes at most one row;
    // nothing else changes (members, roles, invitations and join requests stay, so a restore brings everything back).
    // Returns how many rows were changed: 1 if archived now, 0 if it was archived in the meantime.
    let archive = sqlx::query!(
        r#"
        UPDATE "organization"
        SET "archivedAt" = $2
        WHERE "id" = $1 AND "archivedAt" IS NULL
        "#,
        organization_id,
        clock_now()
    )
    .execute(&mut *transaction)
    .await?;

    if archive.rows_affected() == 0 {
        return Err(OrganizationError::NotFound);
    }

    if let Err(error) = enqueue_subscription_sync(&mut transaction, organization_id).await {
        return Err(OrganizationError::SubscriptionJob(error));
    }

    transaction.commit().await?;
    state.jobs.wake.notify_one();

    // 3. Record who deleted it, on the background queue (best effort, see AuditLogsSystemDesign.md).
    let audit_task = record_audit_event(
        &state.db,
        caller_id.clone(),
        "organization.archived".to_string(),
        "organization".to_string(),
        organization_id.to_string(),
    );
    fire_and_forget(state.background_queue.clone(), audit_task);

    Ok(())
}
