use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    clock::clock_utils::clock_now,
    features::{
        organizations::helpers::check_organization_membership::check_organization_membership,
        teams::teams_errors::TeamError,
        user::user_types::UserId,
    },
};

// The caller (who must be the organization's owner) creates a team in the organization.
// The caller becomes the team's creator, its lead, and its first member.
// The team also gets its one leaderboard, named after it.
// There is no permission for this: only the owner can do it, so the check is on is_owner.
// Organization(NotAMember) if the caller is not a member (or the organization is archived),
// NotOrganizationOwner if the caller is not the owner,
// NameTaken if another team of this organization has the same name (ignoring case),
// InvalidName if the name is not 1 to 50 characters, InvalidDescription if the description is longer than 100
// (the request's garde rules catch both first). A blank or missing description is saved as NULL.
// Returns the new team's id.
pub async fn create_team(
    db: &PgPool,
    caller_id: &UserId,
    organization_id: Uuid,
    name: String,
    description: Option<String>,
) -> Result<Uuid, TeamError> {
    // 1. The caller must be a member, and the owner.
    let caller_membership = check_organization_membership(db, caller_id, organization_id).await?;

    if !caller_membership.is_owner {
        return Err(TeamError::NotOrganizationOwner);
    }

    // 2. Create the team with the caller in it.
    let team_id = Uuid::now_v7();
    let leaderboard_id = Uuid::now_v7();
    let now = clock_now();

    // Creates the team and its leaderboard, and makes the caller the team's first member, in one statement:
    // 1. inserts one row into "team" with the given id, organization, name, description and createdAt;
    //    "creatorId" and "leadId" are both the caller ($4),
    //    NULLIF turns a blank description into NULL, which means "no description",
    // 2. inserts one row into "leaderboard" for the new team, with the team's name and no prizes. It ranks by
    //    money ("metric"); the team's lead or the owner can change that later.
    //    This runs even though nothing reads its result: Postgres always runs INSERTs inside WITH,
    // 3. inserts one row into "teamMember" linking the caller to the new team (the lead must be a member of the team).
    // One statement is all-or-nothing: if any insert fails, no row is saved.
    // Returns nothing but the number of rows inserted into "teamMember" (1).
    // Fails with "teamNameKey" if the name is taken in this organization (TeamError::NameTaken),
    // "teamNameLength" if the name is not 1 to 50 characters (TeamError::InvalidName),
    // or "teamDescriptionLength" if the description is too long (TeamError::InvalidDescription).
    let insert_team = sqlx::query!(
        r#"
        WITH "newTeam" AS (
            INSERT INTO "team" ("id", "organizationId", "name", "creatorId", "leadId", "createdAt", "description")
            VALUES ($1, $2, $3, $4, $4, $5, NULLIF(btrim($6::text), ''))
            RETURNING "id", "organizationId", "name", "leadId", "createdAt"
        ),
        "newLeaderboard" AS (
            INSERT INTO "leaderboard" ("id", "organizationId", "teamId", "name", "metric", "createdAt")
            SELECT $7, "organizationId", "id", "name", 'money', "createdAt" FROM "newTeam"
        )
        INSERT INTO "teamMember" ("teamId", "organizationId", "userId", "createdAt")
        SELECT "id", "organizationId", "leadId", "createdAt" FROM "newTeam"
        "#,
        team_id,
        organization_id,
        name,
        caller_id.0,
        now,
        description,
        leaderboard_id
    )
    .execute(db)
    .await;

    match insert_team {
        Ok(_) => Ok(team_id),
        Err(error) => Err(error.into()),
    }
}
