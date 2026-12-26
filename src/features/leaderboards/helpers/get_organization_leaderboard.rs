use chrono::NaiveDate;
use sqlx::{PgPool, types::Json};
use uuid::Uuid;

use crate::features::{
    leaderboards::leaderboards_types::{LeaderboardMetric, LeaderboardReward, OrganizationLeaderboard},
    organizations::organizations_types::OrganizationCurrency,
};

// Reads an organization's leaderboard (the one that ranks its teams), and works out when the picked month starts and ends.
// `month` is any day of the month; None means this month.
// Does not check who is asking: the caller of this function does that.
pub async fn get_organization_leaderboard(
    db: &PgPool,
    organization_id: Uuid,
    month: Option<NaiveDate>,
) -> Result<Option<OrganizationLeaderboard>, sqlx::Error> {
    // Reads the organization's ($1) leaderboard (the one without a team), its currency and time zone, and how many teams
    // it has. Changes nothing.
    // "picked"."month" is the first day of the picked month ($2), or of this month if $2 is NULL. The months and
    // `AT TIME ZONE` work like in get_team_leaderboard.
    // Returns Some(OrganizationLeaderboard), or None if there is no such organization or it has no leaderboard.
    // Err(sqlx::Error) if the database call fails.
    // `!` tells sqlx the value is never NULL. `: LeaderboardMetric` and `: OrganizationCurrency` decode the Postgres enums,
    // and `: Json<Vec<LeaderboardReward>>` the saved JSON list of prizes.
    sqlx::query_as!(
        OrganizationLeaderboard,
        r#"
        SELECT
            "leaderboard"."id",
            "leaderboard"."name",
            "leaderboard"."metric" AS "metric: LeaderboardMetric",
            "leaderboard"."rewards" AS "rewards: Json<Vec<LeaderboardReward>>",
            "organization"."currency" AS "currency: OrganizationCurrency",
            "organization"."timeZone" AS "time_zone",
            "picked"."month" AS "month!",
            date_trunc('month', "organization"."createdAt" AT TIME ZONE "organization"."timeZone")::date AS "first_month!",
            date_trunc('month', now() AT TIME ZONE "organization"."timeZone")::date AS "current_month!",
            ("picked"."month"::timestamp AT TIME ZONE "organization"."timeZone") AS "month_start!",
            (("picked"."month" + INTERVAL '1 month') AT TIME ZONE "organization"."timeZone") AS "month_end!",
            (SELECT COUNT(*) FROM "team" WHERE "team"."organizationId" = "organization"."id") AS "team_count!"
        FROM "leaderboard"
        JOIN "organization" ON "organization"."id" = "leaderboard"."organizationId"
        CROSS JOIN LATERAL (
            SELECT date_trunc(
                'month',
                COALESCE($2::date::timestamp, now() AT TIME ZONE "organization"."timeZone")
            )::date AS "month"
        ) AS "picked"
        WHERE "leaderboard"."organizationId" = $1 AND "leaderboard"."teamId" IS NULL
        "#,
        organization_id,
        month
    )
    .fetch_optional(db)
    .await
}
