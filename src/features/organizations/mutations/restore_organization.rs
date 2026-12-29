use uuid::Uuid;

use crate::{
    clock::clock_utils::clock_now,
    features::{
        audit_logs::mutations::record_audit_event::record_audit_event,
        background_queue::utils::fire_and_forget::fire_and_forget,
        organizations::{
            organizations_config::ORGANIZATION_RESTORE_WINDOW_IN_DAYS,
            organizations_errors::OrganizationError,
        },
        subscriptions::helpers::enqueue_subscription_sync::enqueue_subscription_sync,
        user::user_types::UserId,
    },
    state::AppState,
};

// The owner restores an archived (deleted) organization within ORGANIZATION_RESTORE_WINDOW_IN_DAYS days.
// It becomes exactly as it was: members, roles, invitations and join requests were never removed.
// Its payments start again too, if the month that was already paid isn't over. Otherwise it is locked until the owner pays.
// NotFound if the caller is not the owner of this organization (other members can't see an archived one, so they
// get the same answer as outsiders), OrganizationNotArchived if it is not archived,
// RestorePeriodEnded if the restore period is over (the daily cron deletes it soon).
// Records an "organization.restored" audit event after the change.
pub async fn restore_organization(
    state: &AppState,
    caller_id: &UserId,
    organization_id: Uuid,
) -> Result<(), OrganizationError> {
    let now = clock_now();

    // 1. Only the owner may restore it. check_organization_membership can't be used here: it treats an archived
    // organization as missing, so this reads the caller's role directly.
    // Reads, for the organization with this id where the caller is the owner: whether it is archived, and whether
    // its restore period is still running (archived less than $3 days before now, $4). Changes nothing.
    // Returns Some({ is_archived, is_within_restore_period }) if the caller is its owner,
    // None if the organization does not exist or the caller is not its owner. Err(sqlx::Error) if the database call fails.
    let organization = sqlx::query!(
        r#"
        SELECT
            ("organization"."archivedAt" IS NOT NULL) AS "is_archived!",
            COALESCE("organization"."archivedAt" > $4::timestamptz - make_interval(days => $3), FALSE) AS "is_within_restore_period!"
        FROM "organization"
        JOIN "organizationMember" ON "organizationMember"."organizationId" = "organization"."id"
        JOIN "organizationRole"
            ON "organizationRole"."id" = "organizationMember"."roleId"
            AND "organizationRole"."isOwner"
        WHERE "organization"."id" = $1 AND "organizationMember"."userId" = $2
        "#,
        organization_id,
        caller_id.0,
        ORGANIZATION_RESTORE_WINDOW_IN_DAYS,
        now
    )
    .fetch_optional(&state.db)
    .await?;

    let Some(organization) = organization else {
        return Err(OrganizationError::NotFound);
    };

    if !organization.is_archived {
        return Err(OrganizationError::OrganizationNotArchived);
    }

    if !organization.is_within_restore_period {
        return Err(OrganizationError::RestorePeriodEnded);
    }

    // 2. Restore it, and save the job that turns its payments back on. In one transaction, so neither happens alone.
    let mut transaction = state.db.begin().await?;

    // Sets the organization's "archivedAt" back to NULL, but only if it is still archived and its restore period is
    // still running (repeats step 1 in case it changed in the meantime). Changes at most one row.
    // Returns how many rows were changed: 1 if restored now, 0 if it was restored or its period ended meanwhile.
    let restore = sqlx::query!(
        r#"
        UPDATE "organization"
        SET "archivedAt" = NULL
        WHERE "id" = $1 AND "archivedAt" > $3::timestamptz - make_interval(days => $2)
        "#,
        organization_id,
        ORGANIZATION_RESTORE_WINDOW_IN_DAYS,
        now
    )
    .execute(&mut *transaction)
    .await?;

    if restore.rows_affected() == 0 {
        return Err(OrganizationError::OrganizationNotArchived);
    }

    if let Err(error) = enqueue_subscription_sync(&mut transaction, organization_id).await {
        return Err(OrganizationError::SubscriptionJob(error));
    }

    transaction.commit().await?;
    state.jobs.wake.notify_one();

    // 3. Record who restored it, on the background queue (best effort, see AuditLogsSystemDesign.md).
    let audit_task = record_audit_event(
        &state.db,
        caller_id.clone(),
        "organization.restored".to_string(),
        "organization".to_string(),
        organization_id.to_string(),
    );
    fire_and_forget(state.background_queue.clone(), audit_task);

    Ok(())
}
