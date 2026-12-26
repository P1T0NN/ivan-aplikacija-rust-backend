use sqlx::PgPool;
use uuid::Uuid;

use crate::features::{
    audit_logs::mutations::record_audit_event::record_audit_event,
    background_queue::{background_queue_types::BackgroundQueue, utils::fire_and_forget::fire_and_forget},
    organizations::helpers::check_organization_membership::check_organization_membership,
    teams::teams_errors::TeamError,
    user::user_types::UserId,
};

// The caller (who must be the organization's owner) deletes the team for good. It can't be restored.
// Its members stay in the organization and in their other teams.
// Organization(NotAMember) if the caller is not in the organization (or it is archived),
// NotOrganizationOwner if the caller is not the owner (the team's lead can't delete it),
// NotFound if the team is not in this organization.
// Records a "team.deleted" audit event after the change.
pub async fn delete_team(
    db: &PgPool,
    background_queue: BackgroundQueue,
    caller_id: &UserId,
    organization_id: Uuid,
    team_id: Uuid,
) -> Result<(), TeamError> {
    // 1. The caller must be a member, and the owner.
    let caller_membership = check_organization_membership(db, caller_id, organization_id).await?;

    if !caller_membership.is_owner {
        return Err(TeamError::NotOrganizationOwner);
    }

    // 2. Delete the team.
    // Deletes one row of "team". ON DELETE CASCADE also deletes the team's rows in "teamMember".
    // Returns how many teams were deleted: 1, or 0 if this organization has no team with this id.
    // Err(sqlx::Error) if the database call fails.
    let delete = sqlx::query!(
        r#"
        DELETE FROM "team"
        WHERE "id" = $1 AND "organizationId" = $2
        "#,
        team_id,
        organization_id
    )
    .execute(db)
    .await?;

    if delete.rows_affected() == 0 {
        return Err(TeamError::NotFound);
    }

    // 3. Record who deleted the team, on the background queue (best effort, see AuditLogsSystemDesign.md).
    let audit_task = record_audit_event(
        db,
        caller_id.clone(),
        "team.deleted".to_string(),
        "team".to_string(),
        team_id.to_string(),
    );
    fire_and_forget(background_queue, audit_task);

    Ok(())
}
