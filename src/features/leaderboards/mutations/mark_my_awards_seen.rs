use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    clock::clock_utils::clock_now,
    features::{leaderboards::leaderboards_errors::LeaderboardError, user::user_types::UserId},
};

// The caller has seen the "you won" message of these prizes, so it is not shown again on any of their devices.
// Ids of someone else's prizes, of ones already seen, or that don't exist are ignored: nothing has to be done for them.
pub async fn mark_my_awards_seen(db: &PgPool, caller_id: &UserId, award_ids: &[Uuid]) -> Result<(), LeaderboardError> {
    // Sets "seenAt" to now ($3) on the prizes with these ids ($2), but only the caller's own ($1) that are not seen yet.
    // Changes nothing else. Returns the number of changed rows (not used). Err(sqlx::Error) if the database call fails.
    // `= ANY($2)` means "is one of the ids in the list".
    sqlx::query!(
        r#"
        UPDATE "leaderboardAward"
        SET "seenAt" = $3
        WHERE "userId" = $1 AND "id" = ANY($2) AND "seenAt" IS NULL
        "#,
        caller_id.0,
        award_ids,
        clock_now()
    )
    .execute(db)
    .await?;

    Ok(())
}
