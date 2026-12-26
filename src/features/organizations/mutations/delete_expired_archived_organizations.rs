use sqlx::PgPool;

use crate::{
    clock::clock_utils::clock_now,
    features::organizations::{
        organizations_config::ORGANIZATION_RESTORE_WINDOW_IN_DAYS,
        organizations_errors::OrganizationError,
    },
};

// Run once a day by the cron in crons.rs: deletes for good every organization that was archived (deleted by its owner)
// at least ORGANIZATION_RESTORE_WINDOW_IN_DAYS days ago and was not restored.
pub async fn delete_expired_archived_organizations(db: &PgPool) -> Result<(), OrganizationError> {
    // Deletes every organization whose "archivedAt" is $1 days or more before now ($2), using the index
    // "organizationArchivedAtIdx". ON DELETE CASCADE also deletes their roles, role permissions, members,
    // invitations and join requests. Users themselves stay. Active organizations ("archivedAt" NULL) are never touched.
    // Returns the number of deleted organizations (not used).
    sqlx::query!(
        r#"
        DELETE FROM "organization"
        WHERE "archivedAt" <= $2::timestamptz - make_interval(days => $1)
        "#,
        ORGANIZATION_RESTORE_WINDOW_IN_DAYS,
        clock_now()
    )
    .execute(db)
    .await?;

    Ok(())
}
