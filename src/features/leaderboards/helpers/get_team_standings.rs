use sqlx::PgPool;
use uuid::Uuid;

use crate::features::{
    leaderboards::leaderboards_types::{LeaderboardMetric, OrganizationLeaderboard, TeamStanding},
    user::user_types::UserId,
};

// Ranks an organization's teams by the sales recorded for them in one month, and reads one page.
// Every sale recorded for a team counts, also from someone who left the team since: the team earned it.
// `leaderboard` is the organization's leaderboard for that month (from get_organization_leaderboard). Its `metric`
// decides the score.
// `can_view_all_teams`: whether the caller has the view_all_teams permission. It only decides `can_open`.
// The caller's own teams are always included, also when they are on another page (`is_on_page` is false then).
// Does not check who is asking: the caller of this function does that.
pub async fn get_team_standings(
    db: &PgPool,
    organization_id: Uuid,
    caller_id: &UserId,
    can_view_all_teams: bool,
    leaderboard: &OrganizationLeaderboard,
    limit: i64,
    offset: i64,
) -> Result<Vec<TeamStanding>, sqlx::Error> {
    // Ranks every team the organization has now. Changes nothing. In three steps:
    // 1. "totals": the score of each team, from the organization's ($1) sales in the month ($4 until $5).
    //    It is one sum: of the amounts if the leaderboard ranks by money ($3), or of 1 per sale, which counts them,
    // 2. "scored": every team with its score, and whether the caller ($2) is in it. LEFT JOIN keeps teams without
    //    sales, with 0. Sales without a team match no team, so they count for nobody,
    // 3. "ranked": "rank" is the place that is shown (same score, same place: 1, 1, 3), and "position" is the row's
    //    number in the list (1, 2, 3), where ties are ordered by name and then id, so every team is on exactly one page.
    // "can_open": true if the caller is in the team, or may see all teams ($8). Same rule as require_team_visible.
    // Returns the rows from position $7 + 1 to $7 + $6 (offset and limit, from calculate_offset_pagination),
    // and the caller's teams, best first. An empty Vec past the last page, if the caller is in no team.
    // Err(sqlx::Error) if the database call fails.
    // SUM of BIGINT is a decimal type, and ::bigint makes it i64. `!` tells sqlx the value is never NULL.
    // `$3::"leaderboardMetric"` and `as LeaderboardMetric` tell Postgres and sqlx the value is the metric enum.
    sqlx::query_as!(
        TeamStanding,
        r#"
        WITH "totals" AS (
            SELECT
                "teamId",
                SUM(CASE WHEN $3::"leaderboardMetric" = 'money' THEN "amount" ELSE 1 END)::bigint AS "score"
            FROM "sale"
            WHERE "organizationId" = $1 AND "createdAt" >= $4 AND "createdAt" < $5
            GROUP BY "teamId"
        ),
        "scored" AS (
            SELECT
                "team"."id",
                "team"."name",
                COALESCE("totals"."score", 0) AS "score",
                EXISTS (
                    SELECT 1 FROM "teamMember"
                    WHERE "teamMember"."teamId" = "team"."id" AND "teamMember"."userId" = $2
                ) AS "isYourTeam"
            FROM "team"
            LEFT JOIN "totals" ON "totals"."teamId" = "team"."id"
            WHERE "team"."organizationId" = $1
        ),
        "ranked" AS (
            SELECT
                *,
                RANK() OVER (ORDER BY "score" DESC) AS "rank",
                ROW_NUMBER() OVER (ORDER BY "score" DESC, "name", "id") AS "position"
            FROM "scored"
        )
        SELECT
            "id" AS "team_id!",
            "name" AS "name!",
            "rank" AS "rank!",
            "score" AS "score!",
            "isYourTeam" AS "is_your_team!",
            ("isYourTeam" OR $8) AS "can_open!",
            ("position" > $7::bigint AND "position" <= $7::bigint + $6::bigint) AS "is_on_page!"
        FROM "ranked"
        WHERE "isYourTeam" OR ("position" > $7::bigint AND "position" <= $7::bigint + $6::bigint)
        ORDER BY "position"
        "#,
        organization_id,
        caller_id.0,
        leaderboard.metric as LeaderboardMetric,
        leaderboard.month_start,
        leaderboard.month_end,
        limit,
        offset,
        can_view_all_teams
    )
    .fetch_all(db)
    .await
}
