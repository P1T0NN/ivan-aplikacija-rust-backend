use chrono::NaiveDate;
use sqlx::{PgPool, types::Json};
use uuid::Uuid;

use crate::features::{
    leaderboards::leaderboards_types::{LeaderboardMetric, LeaderboardReward, TeamLeaderboard},
    organizations::organizations_types::OrganizationCurrency,
    user::user_types::UserId,
};

// Reads a team's leaderboard, and works out when the picked month starts and ends.
// `month` is any day of the month; None means this month.
// Does not check who is asking: the caller of this function does that.
pub async fn get_team_leaderboard(
    db: &PgPool,
    organization_id: Uuid,
    team_id: Uuid,
    month: Option<NaiveDate>,
) -> Result<Option<TeamLeaderboard>, sqlx::Error> {
    // Reads the leaderboard of this team, its organization's currency and time zone, and the team's lead and how many
    // people are in it. Changes nothing.
    // "picked"."month" is the first day of the picked month ($3), or of this month if $3 is NULL.
    // `AT TIME ZONE` does two things here. On a saved moment (now(), "createdAt") it gives the date and time a clock in
    // the organization's time zone shows. On a date without a time zone ("month") it gives the exact moment that clock
    // shows midnight. So "month_start" and "month_end" are right in the months the clock changes too.
    // Returns Some(TeamLeaderboard), or None if this organization has no such team or the team has no leaderboard.
    // Err(sqlx::Error) if the database call fails.
    // `!` tells sqlx the value is never NULL. `: LeaderboardMetric` and `: OrganizationCurrency` decode the Postgres enums.
    // `: UserId` decodes the text id into the UserId wrapper, and `: Json<Vec<LeaderboardReward>>` the saved JSON list of prizes.
    sqlx::query_as!(
        TeamLeaderboard,
        r#"
        SELECT
            "leaderboard"."id",
            "leaderboard"."name",
            "leaderboard"."metric" AS "metric: LeaderboardMetric",
            "leaderboard"."rewards" AS "rewards: Json<Vec<LeaderboardReward>>",
            "organization"."currency" AS "currency: OrganizationCurrency",
            "organization"."timeZone" AS "time_zone",
            "picked"."month" AS "month!",
            date_trunc('month', "team"."createdAt" AT TIME ZONE "organization"."timeZone")::date AS "first_month!",
            date_trunc('month', now() AT TIME ZONE "organization"."timeZone")::date AS "current_month!",
            ("picked"."month"::timestamp AT TIME ZONE "organization"."timeZone") AS "month_start!",
            (("picked"."month" + INTERVAL '1 month') AT TIME ZONE "organization"."timeZone") AS "month_end!",
            "team"."leadId" AS "lead_id: UserId",
            (SELECT COUNT(*) FROM "teamMember" WHERE "teamMember"."teamId" = "team"."id") AS "member_count!"
        FROM "leaderboard"
        JOIN "team" ON "team"."id" = "leaderboard"."teamId"
        JOIN "organization" ON "organization"."id" = "leaderboard"."organizationId"
        CROSS JOIN LATERAL (
            SELECT date_trunc(
                'month',
                COALESCE($3::date::timestamp, now() AT TIME ZONE "organization"."timeZone")
            )::date AS "month"
        ) AS "picked"
        WHERE "leaderboard"."teamId" = $1 AND "leaderboard"."organizationId" = $2
        "#,
        team_id,
        organization_id,
        month
    )
    .fetch_optional(db)
    .await
}
