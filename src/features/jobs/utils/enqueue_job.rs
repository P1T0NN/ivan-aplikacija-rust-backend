use chrono::{DateTime, Utc};
use serde_json::Value;
use uuid::Uuid;

use crate::{clock::clock_utils::clock_now, features::jobs::{jobs_errors::JobError, jobs_types::{JobQueue}}};
use crate::features::posthog::utils::posthog_report_failed_job::posthog_report_failed_job;

pub async fn enqueue_job(
    jobs: &JobQueue,
    // None creates a new job. Some((job_id, attempt_count)) reports a failure for that specific attempt.
    // The job ID stays the same on every attempt, so the retry query also checks the attempt number.
    // If attempt 1 reports a failure after attempt 2 starts, its update affects zero rows.
    claim: Option<(Uuid, i16)>,
    job_last_error: Option<&String>,
    job_type: String,
    payload: Value,
    run_at: DateTime<Utc>
) -> Result<(), JobError> {
    let now = clock_now();

    let result = match claim {
        Some((id, attempt_count)) => {
            // If the original attempt is still running, reschedules the job or marks it failed on its sixth attempt, records the error, and clears the claim.
            // Reports the number of rows updated.
            sqlx::query!(
                r#"
                UPDATE "job"
                SET "status" = CASE
                        WHEN "attemptCount" = 6 THEN 'failed'::"jobStatus"
                        ELSE 'pending'::"jobStatus"
                    END,
                    "runAt" = CASE WHEN "attemptCount" < 6 THEN $2 ELSE "runAt" END,
                    "claimExpiresAt" = NULL,
                    "lastError" = $3,
                    "finishedAt" = CASE WHEN "attemptCount" = 6 THEN $4::timestamptz END
                WHERE "id" = $1 AND "status" = 'running'
                  AND "attemptCount" = $5
                "#,
                id,
                run_at,
                job_last_error,
                now,
                attempt_count,
            )
            .execute(&jobs.db)
            .await
        }
        None => {
            // Inserts a pending job with the supplied type, payload, run time, and creation time and reports the number of rows affected.
            sqlx::query!(
                r#"
                INSERT INTO "job" ("jobType", "payload", "runAt", "createdAt")
                VALUES ($1, $2, $3, $4)
                "#,
                job_type,
                payload,
                run_at,
                now,
            )
            .execute(&jobs.db)
            .await
        }
    };

    match result {
        Ok(result) if result.rows_affected() == 0 => Ok(()),
        Ok(_) => {
            jobs.wake.notify_one();
            if let Some((job_id, 6)) = claim {
                posthog_report_failed_job(job_id, &job_type, 6, "Job exhausted its retry attempts");
            }
            Ok(())
        },
        Err(error) => return Err(error.into())
    }
}
 
