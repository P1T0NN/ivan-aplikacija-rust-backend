use chrono::NaiveDate;
use sqlx::PgPool;
use uuid::Uuid;

use crate::features::{
    leaderboards::leaderboards_types::{LeaderboardMetric, LeaderboardWinner},
    user::user_types::UserId,
};

// Reads who won the prizes of a leaderboard (a team's or the organization's) in one month. `month` is its first day (from get_team_leaderboard).
// Empty for the current month, and for a month without winners.
// Does not check who is asking: the caller of this function does that.
pub async fn get_leaderboard_winners(
    db: &PgPool,
    caller_id: &UserId,
    leaderboard_id: Uuid,
    month: NaiveDate,
) -> Result<Vec<LeaderboardWinner>, sqlx::Error> {
    // Reads the rows of "leaderboardAward" of this leaderboard ($1) and month ($2). Changes nothing.
    // The name, prize and score are the ones saved when the prize was won. Only the picture is the winner's current one:
    // LEFT JOIN keeps winners who deleted their account, with their id and picture NULL.
    // "team_name" is the winning team on the organization's leaderboard, and NULL on a team's.
    // "is_you": true if the caller ($3) won it. COALESCE makes it FALSE instead of NULL for a deleted account.
    // Best place first, people tied for it by name, with the id last so the order never changes.
    // Returns one LeaderboardWinner per prize, or an empty Vec if there are none. Err(sqlx::Error) if the call fails.
    // `!` tells sqlx the value is never NULL, `?` that it can be. `: UserId` decodes the text id into the UserId wrapper.
    sqlx::query_as!(
        LeaderboardWinner,
        r#"
        SELECT
            "leaderboardAward"."id" AS "id!",
            "leaderboardAward"."userId" AS "user_id?: UserId",
            "leaderboardAward"."userName" AS "name!",
            "user"."image" AS "image?",
            "leaderboardAward"."teamName" AS "team_name?",
            "leaderboardAward"."place" AS "place!",
            "leaderboardAward"."prize" AS "prize!",
            "leaderboardAward"."metric" AS "metric!: LeaderboardMetric",
            "leaderboardAward"."score" AS "score!",
            COALESCE("leaderboardAward"."userId" = $3, FALSE) AS "is_you!"
        FROM "leaderboardAward"
        LEFT JOIN "user" ON "user"."id" = "leaderboardAward"."userId"
        WHERE "leaderboardAward"."leaderboardId" = $1 AND "leaderboardAward"."month" = $2
        ORDER BY "leaderboardAward"."place", "leaderboardAward"."userName", "leaderboardAward"."id"
        "#,
        leaderboard_id,
        month,
        caller_id.0
    )
    .fetch_all(db)
    .await
}
