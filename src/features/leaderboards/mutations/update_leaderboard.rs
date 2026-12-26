use sqlx::{PgPool, types::Json};
use uuid::Uuid;

use crate::features::{
    leaderboards::{
        leaderboards_errors::LeaderboardError,
        leaderboards_types::{LeaderboardMetric, LeaderboardReward, UpdateLeaderboardRequest},
    },
    teams::helpers::require_team_lead_or_owner::require_team_lead_or_owner,
    user::user_types::UserId,
};

// The caller (the team's lead or the organization's owner) changes the team's leaderboard: its name, what it ranks by,
// and its prizes. `None` leaves that part as it is. An empty list removes the prizes.
// The ranking is worked out when it is read, so a new `metric` changes past months too, but not prizes already won.
// Organization(NotAMember) if the caller is not in the organization (or it is archived),
// Team(NotFound) if the team is not in this organization or the caller may not see it,
// Team(NotTeamLeadOrOwner) if the caller is neither,
// NotFound if the team has no leaderboard,
// InvalidName if the name is not 1 to 50 characters (the request's garde rules catch it first).
pub async fn update_leaderboard(
    db: &PgPool,
    caller_id: &UserId,
    organization_id: Uuid,
    team_id: Uuid,
    changes: UpdateLeaderboardRequest,
) -> Result<(), LeaderboardError> {
    // 1. The caller must be the team's lead or the organization's owner, and the team must be in this organization.
    require_team_lead_or_owner(db, caller_id, organization_id, team_id).await?;

    // 2. Update it.
    // Sets "name", "metric" and "rewards" to the new values, or keeps the old one where the new value is
    // NULL (COALESCE). Changes at most one row of "leaderboard", nothing else.
    // Returns how many rows were changed: 1 if updated, 0 if the team has no leaderboard or was deleted after step 1.
    // Fails with "leaderboardNameLength" if the name is not 1 to 50 characters (LeaderboardError::InvalidName).
    // `::text` and the others tell Postgres the type of the values that can be NULL.
    // `Json` saves the list of prizes as JSON: [{ "place": 1, "prize": "..." }].
    let update = sqlx::query!(
        r#"
        UPDATE "leaderboard"
        SET "name" = COALESCE($3::text, "name"),
            "metric" = COALESCE($4::"leaderboardMetric", "metric"),
            "rewards" = COALESCE($5::jsonb, "rewards")
        WHERE "teamId" = $1 AND "organizationId" = $2
        "#,
        team_id,
        organization_id,
        changes.name,
        changes.metric as Option<LeaderboardMetric>,
        changes.rewards.map(Json) as Option<Json<Vec<LeaderboardReward>>>
    )
    .execute(db)
    .await?;

    if update.rows_affected() == 0 {
        return Err(LeaderboardError::NotFound);
    }

    Ok(())
}
