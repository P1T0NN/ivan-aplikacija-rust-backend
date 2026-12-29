use sqlx::PgConnection;
use uuid::Uuid;

use crate::{clock::clock_utils::clock_now, features::user::user_types::UserId};

// Makes the owner of each of these organizations the lead of every team the user leads there. For organizations nobody
// can open (archived or locked), where the user can't pick a new lead themselves but still wants to go.
// `connection` is the caller's transaction, so a team is never left between two leads.
pub async fn give_teams_to_owner(
    connection: &mut PgConnection,
    user_id: &UserId,
    organization_ids: &[Uuid],
) -> Result<(), sqlx::Error> {
    // The lead must be a member of the team, so this first adds each owner to the teams the user ($1) leads in these
    // organizations ($2).
    // Inserts one row into "teamMember" per team, and skips teams the owner is already in.
    // Returns the number of added rows (not used). Err(sqlx::Error) if the database call fails.
    sqlx::query!(
        r#"
        INSERT INTO "teamMember" ("teamId", "organizationId", "userId", "createdAt")
        SELECT "team"."id", "team"."organizationId", "organizationMember"."userId", $3
        FROM "team"
        JOIN "organizationRole"
            ON "organizationRole"."organizationId" = "team"."organizationId" AND "organizationRole"."isOwner"
        JOIN "organizationMember" ON "organizationMember"."roleId" = "organizationRole"."id"
        WHERE "team"."leadId" = $1 AND "team"."organizationId" = ANY($2)
        ON CONFLICT ("teamId", "userId") DO NOTHING
        "#,
        user_id.0,
        organization_ids,
        clock_now()
    )
    .execute(&mut *connection)
    .await?;

    // Makes the organization's owner the lead of every team the user ($1) leads in these organizations ($2).
    // Changes "leadId" of those teams. Returns the number of changed teams (not used).
    // Err(sqlx::Error) if the database call fails.
    sqlx::query!(
        r#"
        UPDATE "team"
        SET "leadId" = "organizationMember"."userId"
        FROM "organizationRole"
        JOIN "organizationMember" ON "organizationMember"."roleId" = "organizationRole"."id"
        WHERE "organizationRole"."organizationId" = "team"."organizationId"
            AND "organizationRole"."isOwner"
            AND "team"."organizationId" = ANY($2)
            AND "team"."leadId" = $1
        "#,
        user_id.0,
        organization_ids
    )
    .execute(&mut *connection)
    .await?;

    Ok(())
}
