use sqlx::PgPool;
use uuid::Uuid;

use crate::features::{teams::teams_errors::TeamError, user::user_types::UserId};

// Returns the user id of the team's lead (every team has one).
// NotFound if the team is not in this organization, so this also checks that the team exists there.
// Does not check who is asking: the caller's rights must be checked separately.
pub async fn get_team_lead_id(db: &PgPool, organization_id: Uuid, team_id: Uuid) -> Result<UserId, TeamError> {
    // Reads the user id of the team's lead. Changes nothing.
    // Returns Some(lead_id), or None if this organization has no team with this id.
    // Err(sqlx::Error) if the database call fails.
    // `: UserId` tells sqlx to return the id as a UserId instead of a plain String.
    let lead_id = sqlx::query_scalar!(
        r#"
        SELECT "leadId" AS "lead_id: UserId" FROM "team"
        WHERE "id" = $1 AND "organizationId" = $2
        "#,
        team_id,
        organization_id
    )
    .fetch_optional(db)
    .await?;

    match lead_id {
        Some(lead_id) => Ok(lead_id),
        None => Err(TeamError::NotFound),
    }
}
