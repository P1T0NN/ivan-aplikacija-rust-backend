use sqlx::PgPool;

use crate::{clock::clock_utils::clock_now, features::leaderboards::leaderboards_errors::LeaderboardError};

// Run once an hour by the cron in crons.rs: when a month is over in an organization's time zone, gives out the prizes of
// its leaderboards for that month.
// On a team's leaderboard, members are ranked like in get_leaderboard_standings: everyone who is in the team now.
// On the organization's leaderboard, teams are ranked like in get_team_standings: every sale recorded for the team
// counts. The prize of a winning team goes to the person who leads it when the prizes are given out.
// Everyone tied for a place with a prize wins it. Nobody wins without a sale.
// Running it again, or on two servers at once, is safe: every month is closed only once per organization.
// Only looks at the last month, so a month is skipped if the server is off for the whole month after it.
pub async fn award_leaderboard_prizes(db: &PgPool) -> Result<(), LeaderboardError> {
    // One statement, so a month is never closed without its prizes. $1 is now. In five steps:
    // 1. "closed": inserts one row into "organizationMonthClose" for every organization and its last month.
    //    ON CONFLICT DO NOTHING skips the ones that are already closed, and RETURNING gives only the new ones,
    //    so the steps below do nothing for a month that was closed before,
    // 2. "boards": the leaderboards of those organizations that have a prize, with the exact moments the month starts and
    //    ends: midnight in the organization's time zone. A leaderboard made after the month ended is left out: its
    //    prize was not for that month,
    // 3. "scored": the score of everyone who sold something in that month. It is one sum: of the amounts if the
    //    leaderboard ranks by money, or of 1 per sale, which counts them. UNION ALL puts two lists together:
    //    the members on their team's leaderboard, and the teams on the organization's ("teamId" is NULL), each team
    //    with its lead as the user who gets the prize,
    // 4. "ranked": the place of every member or team on their leaderboard (same score, same place: 1, 1, 3),
    // 5. inserts one row into "leaderboardAward" for everyone whose place has a prize. jsonb_to_recordset turns the
    //    saved list of prizes into rows. The names, the prize and the score are copied, so they never change later.
    // Returns the number of prizes given out (not used). Err(sqlx::Error) if the database call fails, and then nothing
    // is saved, so the next run tries again.
    sqlx::query!(
        r#"
        WITH "closed" AS (
            INSERT INTO "organizationMonthClose" ("organizationId", "month", "closedAt")
            SELECT "id", (date_trunc('month', $1::timestamptz AT TIME ZONE "timeZone") - INTERVAL '1 month')::date, $1
            FROM "organization"
            ON CONFLICT ("organizationId", "month") DO NOTHING
            RETURNING "organizationId", "month"
        ),
        "boards" AS (
            SELECT
                "leaderboard"."id",
                "leaderboard"."organizationId",
                "leaderboard"."teamId",
                "leaderboard"."metric",
                "closed"."month",
                "closed"."month"::timestamp AT TIME ZONE "organization"."timeZone" AS "monthStart",
                ("closed"."month" + INTERVAL '1 month') AT TIME ZONE "organization"."timeZone" AS "monthEnd"
            FROM "closed"
            JOIN "organization" ON "organization"."id" = "closed"."organizationId"
            JOIN "leaderboard" ON "leaderboard"."organizationId" = "closed"."organizationId"
            WHERE "leaderboard"."rewards" <> '[]'::jsonb
                AND "leaderboard"."createdAt"
                    < (("closed"."month" + INTERVAL '1 month') AT TIME ZONE "organization"."timeZone")
        ),
        "scored" AS (
            SELECT
                "boards"."id" AS "leaderboardId",
                "boards"."month",
                NULL::text AS "teamName",
                "user"."id" AS "userId",
                "user"."name" AS "userName",
                SUM(CASE WHEN "boards"."metric" = 'money' THEN "sale"."amount" ELSE 1 END)::bigint AS "score"
            FROM "boards"
            JOIN "sale" ON "sale"."teamId" = "boards"."teamId"
                AND "sale"."createdAt" >= "boards"."monthStart" AND "sale"."createdAt" < "boards"."monthEnd"
            JOIN "teamMember" ON "teamMember"."teamId" = "sale"."teamId" AND "teamMember"."userId" = "sale"."userId"
            JOIN "user" ON "user"."id" = "teamMember"."userId"
            GROUP BY "boards"."id", "boards"."month", "user"."id"
            UNION ALL
            SELECT
                "boards"."id",
                "boards"."month",
                "team"."name",
                "user"."id",
                "user"."name",
                SUM(CASE WHEN "boards"."metric" = 'money' THEN "sale"."amount" ELSE 1 END)::bigint
            FROM "boards"
            JOIN "team" ON "team"."organizationId" = "boards"."organizationId"
            JOIN "sale" ON "sale"."teamId" = "team"."id"
                AND "sale"."createdAt" >= "boards"."monthStart" AND "sale"."createdAt" < "boards"."monthEnd"
            JOIN "user" ON "user"."id" = "team"."leadId"
            WHERE "boards"."teamId" IS NULL
            GROUP BY "boards"."id", "boards"."month", "team"."id", "user"."id"
        ),
        "ranked" AS (
            SELECT *, RANK() OVER (PARTITION BY "leaderboardId" ORDER BY "score" DESC) AS "rank"
            FROM "scored"
        )
        INSERT INTO "leaderboardAward" (
            "organizationId", "leaderboardId", "leaderboardName", "month", "place", "prize", "metric", "score",
            "teamName", "userId", "userName", "createdAt"
        )
        SELECT
            "leaderboard"."organizationId", "leaderboard"."id", "leaderboard"."name", "ranked"."month",
            "reward"."place", "reward"."prize", "leaderboard"."metric", "ranked"."score",
            "ranked"."teamName", "ranked"."userId", "ranked"."userName", $1
        FROM "ranked"
        JOIN "leaderboard" ON "leaderboard"."id" = "ranked"."leaderboardId"
        CROSS JOIN LATERAL jsonb_to_recordset("leaderboard"."rewards") AS "reward" ("place" integer, "prize" text)
        WHERE "reward"."place" = "ranked"."rank"
        "#,
        clock_now()
    )
    .execute(db)
    .await?;

    Ok(())
}
