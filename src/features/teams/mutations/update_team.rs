use sqlx::PgPool;
use uuid::Uuid;

use crate::features::{
    teams::{helpers::require_team_lead_or_owner::require_team_lead_or_owner, teams_errors::TeamError},
    user::user_types::UserId,
};

// The caller (the team's lead or the organization's owner) changes the team's name and/or description.
// `None` leaves that part as it is. A blank description ("" or only spaces) removes it.
// Organization(NotAMember) if the caller is not in the organization (or it is archived),
// NotFound if the team is not in this organization or the caller may not see it,
// NotTeamLeadOrOwner if the caller is neither,
// NameTaken if another team of this organization has the same name (ignoring case),
// InvalidName if the name is not 1 to 50 characters, InvalidDescription if the description is longer than 100
// (the request's garde rules catch both first).
pub async fn update_team(
    db: &PgPool,
    caller_id: &UserId,
    organization_id: Uuid,
    team_id: Uuid,
    name: Option<String>,
    description: Option<String>,
) -> Result<(), TeamError> {
    // 1. The caller must be the team's lead or the organization's owner, and the team must be in this organization.
    require_team_lead_or_owner(db, caller_id, organization_id, team_id).await?;

    // 2. Update it.
    // Sets the team's "name" to $3, or keeps the old one when $3 is NULL (COALESCE).
    // Sets "description" to $4 without spaces around it, or keeps the old one when $4 is NULL.
    // NULLIF turns a blank description into NULL, which means "no description".
    // Changes at most one row of "team", nothing else.
    // Returns how many rows were changed: 1 if updated, 0 if the team was deleted after step 1.
    // Fails with "teamNameKey" if the name is taken in this organization (TeamError::NameTaken),
    // "teamNameLength" if the name is not 1 to 50 characters (TeamError::InvalidName),
    // or "teamDescriptionLength" if the description is too long (TeamError::InvalidDescription).
    // `::text` tells Postgres the type of the values that can be NULL.
    let update = sqlx::query!(
        r#"
        UPDATE "team"
        SET "name" = COALESCE($3::text, "name"),
            "description" = CASE WHEN $4::text IS NULL THEN "description" ELSE NULLIF(btrim($4::text), '') END
        WHERE "id" = $1 AND "organizationId" = $2
        "#,
        team_id,
        organization_id,
        name,
        description
    )
    .execute(db)
    .await?;

    if update.rows_affected() == 0 {
        return Err(TeamError::NotFound);
    }

    Ok(())
}
