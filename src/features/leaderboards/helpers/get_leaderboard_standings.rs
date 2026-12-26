use sqlx::PgPool;
use uuid::Uuid;

use crate::features::{
    leaderboards::leaderboards_types::{LeaderboardMetric, LeaderboardStanding, TeamLeaderboard},
    user::user_types::UserId,
};

// Ranks a team's members by the sales they recorded for the team in one month, and reads one page.
// `leaderboard` is the team's leaderboard for that month (from get_team_leaderboard). Its `metric` decides the score.
// The caller's own row is always included, also when it is on another page (`is_on_page` is false then).
// Does not check who is asking: the caller of this function does that.
pub async fn get_leaderboard_standings(
    db: &PgPool,
    team_id: Uuid,
    caller_id: &UserId,
    leaderboard: &TeamLeaderboard,
    limit: i64,
    offset: i64,
) -> Result<Vec<LeaderboardStanding>, sqlx::Error> {
    // Ranks everyone who is in the team now. Changes nothing. In three steps:
    // 1. "totals": the score of each seller, from the sales recorded for this team ($1) in the month ($4 until $5).
    //    It is one sum: of the amounts if the leaderboard ranks by money ($3), or of 1 per sale, which counts them,
    // 2. "scored": every member of the team with their score. LEFT JOIN keeps members without sales, with 0,
    // 3. "ranked": "rank" is the place that is shown (same score, same place: 1, 1, 3), and "position" is the row's
    //    number in the list (1, 2, 3), where ties are ordered by name and then id, so every member is on exactly one page.
    // Everyone is ranked before the page is cut out, so number 16 is still number 16 on page 2.
    // Returns the rows from position $7 + 1 to $7 + $6 (offset and limit, from calculate_offset_pagination),
    // and the caller's ($2) row, best first. An empty Vec past the last page, if the caller is not in the team.
    // Err(sqlx::Error) if the database call fails.
    // SUM of BIGINT is a decimal type, and ::bigint makes it i64.
    // `!` tells sqlx the value is never NULL, `?` that it can be. `: UserId` decodes the text id into the UserId wrapper.
    // `$3::"leaderboardMetric"` and `as LeaderboardMetric` tell Postgres and sqlx the value is the metric enum.
    sqlx::query_as!(
        LeaderboardStanding,
        r#"
        WITH "totals" AS (
            SELECT
                "userId",
                SUM(CASE WHEN $3::"leaderboardMetric" = 'money' THEN "amount" ELSE 1 END)::bigint AS "score"
            FROM "sale"
            WHERE "teamId" = $1 AND "createdAt" >= $4 AND "createdAt" < $5
            GROUP BY "userId"
        ),
        "scored" AS (
            SELECT
                "user"."id",
                "user"."name",
                "user"."image",
                COALESCE("totals"."score", 0) AS "score"
            FROM "teamMember"
            JOIN "user" ON "user"."id" = "teamMember"."userId"
            LEFT JOIN "totals" ON "totals"."userId" = "teamMember"."userId"
            WHERE "teamMember"."teamId" = $1
        ),
        "ranked" AS (
            SELECT
                *,
                RANK() OVER (ORDER BY "score" DESC) AS "rank",
                ROW_NUMBER() OVER (ORDER BY "score" DESC, "name", "id") AS "position"
            FROM "scored"
        )
        SELECT
            "id" AS "user_id!: UserId",
            "name" AS "name!",
            "image" AS "image?",
            "rank" AS "rank!",
            "score" AS "score!",
            ("id" = $2) AS "is_you!",
            ("position" > $7::bigint AND "position" <= $7::bigint + $6::bigint) AS "is_on_page!"
        FROM "ranked"
        WHERE "id" = $2 OR ("position" > $7::bigint AND "position" <= $7::bigint + $6::bigint)
        ORDER BY "position"
        "#,
        team_id,
        caller_id.0,
        leaderboard.metric as LeaderboardMetric,
        leaderboard.month_start,
        leaderboard.month_end,
        limit,
        offset
    )
    .fetch_all(db)
    .await
}
