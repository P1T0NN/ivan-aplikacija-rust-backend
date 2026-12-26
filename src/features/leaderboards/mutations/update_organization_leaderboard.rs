use sqlx::{PgPool, types::Json};
use uuid::Uuid;

use crate::features::{
    leaderboards::{
        leaderboards_errors::LeaderboardError,
        leaderboards_types::{LeaderboardMetric, LeaderboardReward, UpdateLeaderboardRequest},
    },
    organizations::{
        helpers::check_organization_membership::check_organization_membership,
        organizations_errors::OrganizationError,
    },
    user::user_types::UserId,
};

// The caller (who must be the organization's owner) changes the organization's leaderboard, the one that ranks its
// teams: its name, what it ranks by, and its prizes. `None` leaves that part as it is. An empty list removes the prizes.
// The ranking is worked out when it is read, so a new `metric` changes past months too, but not prizes already won.
// There is no permission for this: only the owner can do it, so the check is on is_owner.
// Organization(NotAMember) if the caller is not in the organization (or it is archived),
// Organization(InsufficientRole) if the caller is not the owner,
// NotFound if the organization has no leaderboard,
// InvalidName if the name is not 1 to 50 characters (the request's garde rules catch it first).
pub async fn update_organization_leaderboard(
    db: &PgPool,
    caller_id: &UserId,
    organization_id: Uuid,
    changes: UpdateLeaderboardRequest,
) -> Result<(), LeaderboardError> {
    // 1. The caller must be a member, and the owner.
    let caller_membership = check_organization_membership(db, caller_id, organization_id).await?;

    if !caller_membership.is_owner {
        return Err(OrganizationError::InsufficientRole.into());
    }

    // 2. Update it.
    // Sets "name", "metric" and "rewards" of the organization's leaderboard (the one without a team) to the new values,
    // or keeps the old one where the new value is NULL (COALESCE). Changes at most one row of "leaderboard", never a
    // team's. Returns how many rows were changed: 1 if updated, 0 if the organization has no leaderboard.
    // Fails with "leaderboardNameLength" if the name is not 1 to 50 characters (LeaderboardError::InvalidName).
    // `::text` and the others tell Postgres the type of the values that can be NULL.
    // `Json` saves the list of prizes as JSON: [{ "place": 1, "prize": "..." }].
    let update = sqlx::query!(
        r#"
        UPDATE "leaderboard"
        SET "name" = COALESCE($2::text, "name"),
            "metric" = COALESCE($3::"leaderboardMetric", "metric"),
            "rewards" = COALESCE($4::jsonb, "rewards")
        WHERE "organizationId" = $1 AND "teamId" IS NULL
        "#,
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
