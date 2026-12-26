use sqlx::PgPool;
use uuid::Uuid;

use crate::features::{
    audit_logs::mutations::record_audit_event::record_audit_event,
    background_queue::{background_queue_types::BackgroundQueue, utils::fire_and_forget::fire_and_forget},
    teams::{helpers::require_team_lead_or_owner::require_team_lead_or_owner, teams_errors::TeamError},
    user::user_types::UserId,
};

// The caller (the team's lead or the organization's owner) makes another member of the team (the target) its lead.
// The owner does not have to be in the team, but the target does.
// The old lead stays in the team as a normal member. "creatorId" never changes.
// Organization(NotAMember) if the caller is not in the organization (or it is archived),
// NotFound if the team is not in this organization or the caller may not see it,
// NotTeamLeadOrOwner if the caller is neither,
// AlreadyLead if the target already leads the team, MemberNotFound if the target is not in the team,
// TeamChanged if the team changed between these checks and the transfer.
// Records a "team.lead_transferred" audit event after the change.
pub async fn transfer_team_lead(
    db: &PgPool,
    background_queue: BackgroundQueue,
    caller_id: &UserId,
    organization_id: Uuid,
    team_id: Uuid,
    target_user_id: &UserId,
) -> Result<(), TeamError> {
    // 1. The caller must be the team's lead or the organization's owner, and the team must be in this organization.
    let lead_id = require_team_lead_or_owner(db, caller_id, organization_id, team_id).await?;

    // 2. The new lead must be someone other than the current lead, from the same team.
    let target_is_lead = lead_id == *target_user_id;

    if target_is_lead {
        return Err(TeamError::AlreadyLead);
    }

    // Checks whether the target is a member of the team. Changes nothing.
    // Returns true if they are, false if not. Err(sqlx::Error) if the database call fails.
    // `!` tells sqlx EXISTS(...) is never NULL, so the value is `bool`, not `Option<bool>`.
    let target_is_member = sqlx::query_scalar!(
        r#"
        SELECT EXISTS (
            SELECT 1 FROM "teamMember"
            WHERE "teamId" = $1 AND "userId" = $2
        ) AS "target_is_member!"
        "#,
        team_id,
        target_user_id.0
    )
    .fetch_one(db)
    .await?;

    if !target_is_member {
        return Err(TeamError::MemberNotFound);
    }

    // 3. Move the lead.
    // Sets "leadId" of the team to the target ($4). Changes one row of "team".
    // The `"leadId" = $3` check makes it change nothing unless the lead from step 1 is still the lead right now.
    // Returns how many rows were updated: 1 if the lead moved, 0 if someone else became the lead
    // (or the team was deleted). Fails with "teamLeadIdFkey" if the target left the team in the meantime
    // (TeamError::TeamChanged).
    let transfer_lead = sqlx::query!(
        r#"
        UPDATE "team"
        SET "leadId" = $4
        WHERE "id" = $1 AND "organizationId" = $2 AND "leadId" = $3
        "#,
        team_id,
        organization_id,
        lead_id.0,
        target_user_id.0
    )
    .execute(db)
    .await?;

    if transfer_lead.rows_affected() == 0 {
        return Err(TeamError::TeamChanged);
    }

    // 4. Record who handed the team over, on the background queue (best effort, see AuditLogsSystemDesign.md).
    let audit_task = record_audit_event(
        db,
        caller_id.clone(),
        "team.lead_transferred".to_string(),
        "team".to_string(),
        team_id.to_string(),
    );
    fire_and_forget(background_queue, audit_task);

    Ok(())
}
