use serde_json::Value;
use sqlx::PgConnection;

use crate::{clock::clock_utils::clock_now, features::jobs::jobs_errors::JobError};

// Saves a new job inside the caller's transaction, so the job and the caller's own change are saved together or not at all.
// It runs as soon as possible after the commit. The caller must wake the worker after committing, with
// `jobs.wake.notify_one()`: before that the worker can't see the job yet.
// If nothing else has to be saved together with the job, use enqueue_job: that one wakes the worker by itself.
pub async fn enqueue_job_in_transaction(
    connection: &mut PgConnection,
    job_type: &str,
    payload: Value,
) -> Result<(), JobError> {
    // Inserts one pending job with this type and payload, to run now ($3). Returns nothing.
    // Err(sqlx::Error) if the database call fails.
    sqlx::query!(
        r#"
        INSERT INTO "job" ("jobType", "payload", "runAt", "createdAt")
        VALUES ($1, $2, $3, $3)
        "#,
        job_type,
        payload,
        clock_now()
    )
    .execute(connection)
    .await?;

    Ok(())
}
