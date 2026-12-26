use sqlx::PgPool;

use crate::features::{
    leaderboards::{
        leaderboards_config::UNSEEN_AWARDS_LIMIT,
        leaderboards_errors::LeaderboardError,
        leaderboards_types::{LeaderboardMetric, UnseenAward},
    },
    organizations::organizations_types::OrganizationCurrency,
    user::user_types::UserId,
};

// The prizes the caller won and hasn't seen yet, in all their organizations, for the "you won" message.
// Also the ones from teams and organizations they left since: a prize that was won is still theirs.
// No paging: at most UNSEEN_AWARDS_LIMIT at once, and the rest come after these are marked as seen.
pub async fn fetch_my_unseen_awards(db: &PgPool, caller_id: &UserId) -> Result<Vec<UnseenAward>, LeaderboardError> {
    // Reads the caller's ($1) rows of "leaderboardAward" that have no "seenAt", each with its organization's name and
    // currency. Changes nothing. Uses the index "leaderboardAwardUserIdUnseenIdx", which holds only unseen prizes.
    // Oldest month first, then the best place, with the id last so the order never changes. At most $2 rows.
    // Returns one UnseenAward per prize, or an empty Vec if there are none. Err(sqlx::Error) if the database call fails.
    // `AS "..."` renames each column to the struct's field name so query_as! can match them.
    // `: LeaderboardMetric` and `: OrganizationCurrency` decode the Postgres enums into the Rust ones.
    let awards = sqlx::query_as!(
        UnseenAward,
        r#"
        SELECT
            "leaderboardAward"."id",
            "organization"."name" AS "organization_name",
            "leaderboardAward"."leaderboardName" AS "leaderboard_name",
            "leaderboardAward"."teamName" AS "team_name",
            "leaderboardAward"."month",
            "leaderboardAward"."place",
            "leaderboardAward"."prize",
            "leaderboardAward"."metric" AS "metric: LeaderboardMetric",
            "leaderboardAward"."score",
            "organization"."currency" AS "currency: OrganizationCurrency"
        FROM "leaderboardAward"
        JOIN "organization" ON "organization"."id" = "leaderboardAward"."organizationId"
        WHERE "leaderboardAward"."userId" = $1 AND "leaderboardAward"."seenAt" IS NULL
        ORDER BY "leaderboardAward"."month", "leaderboardAward"."place", "leaderboardAward"."id"
        LIMIT $2
        "#,
        caller_id.0,
        UNSEEN_AWARDS_LIMIT
    )
    .fetch_all(db)
    .await?;

    Ok(awards)
}
