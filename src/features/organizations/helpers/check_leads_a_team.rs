use sqlx::PgPool;
use uuid::Uuid;

use crate::features::{organizations::organizations_errors::OrganizationError, user::user_types::UserId};

// Tells whether a user leads at least one team in this organization. A team lead can't leave the organization
// or be removed from it until each of their teams has a new lead (see leave_organization, remove_organization_member).
pub async fn check_leads_a_team(
    db: &PgPool,
    user_id: &UserId,
    organization_id: Uuid,
) -> Result<bool, OrganizationError> {
    // Checks if the user is the lead ("leadId") of at least one team in this organization.
    // Teams in other organizations don't count. Changes nothing.
    // Returns true if they lead one or more teams, false if they lead none.
    // Err(sqlx::Error) if the database call fails.
    // The `!` in `AS "leads_a_team!"` tells sqlx the result is never NULL, so it is `bool`, not `Option<bool>`.
    let leads_a_team = sqlx::query_scalar!(
        r#"
        SELECT EXISTS (
            SELECT 1 FROM "team"
            WHERE "organizationId" = $1 AND "leadId" = $2
        ) AS "leads_a_team!"
        "#,
        organization_id,
        user_id.0
    )
    .fetch_one(db)
    .await?;

    Ok(leads_a_team)
}
