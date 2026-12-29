use chrono::{Duration, TimeDelta};
use resend_rs::Resend;

use crate::{
    clock::clock_utils::clock_now, features::jobs::{jobs_config::JOBS_CONFIG, jobs_errors::JobError, jobs_types::JobQueue, utils::{dispatch_job::dispatch_job, enqueue_job::enqueue_job}},
};
use crate::features::posthog::utils::posthog_report_failed_job::posthog_report_failed_job;
use crate::features::stripe::stripe_client::StripeClient;

// `resend` and `resend_from_email` are for the jobs that send emails, `stripe` is for the one that reads subscriptions.
// Don't pass the whole AppState here: it holds a sender of the background queue, and this worker never ends, so on
// shutdown main would wait forever for that queue to close.
pub async fn run_worker(
    jobs: JobQueue,
    resend: Resend,
    resend_from_email: String,
    stripe: Option<StripeClient>,
) -> Result<(), JobError> {
    println!("[job worker] Started. Checking Postgres for ready jobs.");

    loop {
        let now = clock_now();

        // NOTE FOR ME: Lets say "Worker A" runs job at 10:02 and its claimExpiresAt is at 10:07. If time now is 10:08 and job still says
        // "running", then job is slow or might have crashed. In this case we check all status "running" jobs with claimExpiresAt that expired
        // and in case we find them (In this case Worker A), we update that job attemptCount to +1 without changing its status "running"
        // and give it to "Worker B" with a new claimExpiresAt (If Worker B finds it as next job first, it will, just maybe not this one). In this scenario "Worker B" 
        // has finished the job before "Worker A", so "Worker B" now will update status to success. So now you are asking,
        // but "Worker A" is still running and its slow, what can happen is "Worker A" can 
        // finish already finished job? Yes that's true and duplicate notification can possibly come but slow "Worker A" now cannot mark that job failed/success
        // Both workers can finish the work, so a handler that sends notifications needs to handle being run twice.
        // To see why A can't change the row, look for AND "attemptCount" = $2 in mark_job_success below
        // and AND "attemptCount" = $5 in enqueue_job.rs. A passes 1, but B's claim already changed the row to 2.
        // While A holds the row lock in its database transaction, B skips the job even if the claim expires.
        let claim_expires_at = now + TimeDelta::minutes(5);

        // Marks unlocked expired final attempts as failed, records why and when they failed, and clears their claims.
        // Claims one ready or expired job with attempts left, increments its attempt count, and sets a new expiry.
        // Returns the claimed job if found and the expired final attempts that were just marked failed.
        let claim_results = sqlx::query!(
            r#"
            WITH expired_final_attempts AS (
                UPDATE "job"
                SET "status" = 'failed',
                    "finishedAt" = $1,
                    "claimExpiresAt" = NULL,
                    "lastError" = 'Final attempt claim expired'
                WHERE "id" IN (
                    SELECT "id"
                    FROM "job"
                    WHERE "status" = 'running'
                      AND "claimExpiresAt" <= $1
                      AND "attemptCount" >= 6
                    FOR UPDATE SKIP LOCKED
                )
                RETURNING "id", "jobType", "attemptCount"
            ),
            next_job AS (
                SELECT "id"
                FROM "job"
                WHERE "attemptCount" < 6
                  AND (
                      ("status" = 'pending' AND "runAt" <= $1)
                      OR
                      ("status" = 'running' AND "claimExpiresAt" <= $1)
                  )
                ORDER BY "runAt", "id"
                LIMIT 1
                FOR UPDATE SKIP LOCKED
            ),
            claimed_job AS (
                UPDATE "job" AS j
                SET "status" = 'running',
                    "attemptCount" = j."attemptCount" + 1,
                    "claimExpiresAt" = $2
                FROM next_job
                WHERE j."id" = next_job."id"
                RETURNING j."id", j."jobType", j."payload", j."attemptCount"
            )
            SELECT "id" AS "id!", "jobType" AS "job_type!", "payload" AS "payload!",
                   "attemptCount" AS "attempt_count!", false AS "expired!"
            FROM claimed_job
            UNION ALL
            SELECT "id", "jobType", 'null'::jsonb, "attemptCount", true
            FROM expired_final_attempts
            "#,
            now,
            claim_expires_at
        )
        .fetch_all(&jobs.db)
        .await;

        let claim_results = match claim_results {
            Ok(rows) => rows,
            Err(error) => {
                eprintln!("[job worker] Failed to claim a job. Retrying in 1 second: {error}");
                tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                continue;
            }
        };

        let mut claimed_job = None;
        for job in claim_results {
            if job.expired {
                posthog_report_failed_job(
                    job.id, &job.job_type, job.attempt_count, "Final attempt claim expired",
                );
            } else {
                claimed_job = Some(job);
            }
        }

        match claimed_job {
            Some(job) => {
                println!("[job worker] Claimed job {}.", job.id);

                let mut tx = match jobs.db.begin().await {
                    Ok(tx) => tx,
                    Err(error) => {
                        eprintln!("Failed to start transaction for job {}: {error}", job.id);
                        continue;
                    }
                };

                // Locks this running attempt without changing it and returns its ID if the claim still matches.
                let locked_job = sqlx::query_scalar!(
                    r#"
                    SELECT "id"
                    FROM "job"
                    WHERE "id" = $1
                      AND "status" = 'running'
                      AND "attemptCount" = $2
                    FOR UPDATE
                    "#,
                    job.id,
                    job.attempt_count,
                )
                .fetch_optional(&mut *tx)
                .await;

                match locked_job {
                    Ok(Some(_)) => {}
                    Ok(None) => continue,
                    Err(error) => {
                        eprintln!("Failed to lock job {}: {error}", job.id);
                        continue;
                    }
                }

                match dispatch_job(&mut tx, &resend, &resend_from_email, stripe.as_ref(), &job.id, &job.job_type, &job.payload).await {
                    Ok(_) => {
                        // Marks the job successful if the original attempt is still running, records its finish time, clears its claim, and reports the number of rows updated.
                        let mark_job_success = sqlx::query!(
                            r#"
                            UPDATE "job"
                            SET "status" = 'success',
                                "finishedAt" = clock_timestamp(),
                                "claimExpiresAt" = NULL
                            WHERE "id" = $1 AND "status" = 'running'
                              AND "attemptCount" = $2
                            "#,
                            job.id,
                            job.attempt_count,
                        )
                        .execute(&mut *tx)
                        .await;

                        // SQLx rolls back on drop if we leave this transaction without committing it.
                        match mark_job_success {
                            Ok(row) if row.rows_affected() == 1 => match tx.commit().await {
                                Ok(()) => println!("[job worker] Completed job {}.", job.id),
                                Err(error) => eprintln!("Could not confirm commit for job {}: {error}", job.id),
                            },
                            // As comment explained below, we do not need to write match tx.rollback().await { ... } here becasue
                            // SQLx rolls back automatically when tx gets out of scope. You can put tx.rollback() if you want to log
                            // an error directly. You can do both, it is just preference here.
                            Ok(_) => eprintln!("Job {} completion updated no rows. Rolling back.", job.id),
                            Err(error) => eprintln!("Job {} completion failed. Rolling back: {error}", job.id),
                        }
                    }
                    Err(error) => {
                        eprintln!("Error dispatching job {} on attempt {}: {}", job.id, job.attempt_count, error);

                        if let Err(error) = tx.rollback().await {
                            eprintln!("Failed to rollback job {}: {error}", job.id);
                            continue;
                        }

                        let enqueue_new_job;

                        if job.attempt_count < 5 {
                            enqueue_new_job = enqueue_job(
                                &jobs, 
                                Some((job.id, job.attempt_count)),
                                Some(&error), 
                                job.job_type, 
                                job.payload, 
                                // NOTE FOR ME: I could've left normal without i64::from and defined JOBS_CONFIG to take i64 as type
                                // but that is 16 bytes in total. I researched and it says that if I define i32 and then do i64::from
                                // it will be 8 bytes in total. So tradeoff is just writing i64::from here and we save 8 bytes. I am fine with that
                                now + Duration::minutes(i64::from(JOBS_CONFIG.normal_retry_time_in_minutes))).await;
                        } else {
                            enqueue_new_job = enqueue_job(
                                &jobs, 
                                Some((job.id, job.attempt_count)),
                                Some(&error), 
                                job.job_type, 
                                job.payload, 
                                // NOTE FOR ME: I could've left normal without i64::from and defined JOBS_CONFIG to take i64 as type
                                // but that is 16 bytes in total. I researched and it says that if I define i32 and then do i64::from
                                // it will be 8 bytes in total. So tradeoff is just writing i64::from here and we save 8 bytes. I am fine with that
                                clock_now() + Duration::minutes(i64::from(JOBS_CONFIG.last_retry_time_in_minutes))).await;
                        }

                        if let Err(error) = enqueue_new_job {
                            eprintln!("Error enqueuing new job from run_worker: {}", error)
                        }
                    }
                };
            },
            None => {
                println!("[job worker] No ready jobs available to claim. Waiting for work.");
                // Returns the earliest pending run time or running claim expiry, whichever comes first, without changing any jobs.
                let next_run_at = sqlx::query_scalar!(
                    r#"
                    SELECT "wakeAt" AS "wakeAt!"
                    FROM (
                        SELECT "runAt" AS "wakeAt"
                        FROM "job"
                        WHERE "status" = 'pending'
                        UNION ALL
                        SELECT "claimExpiresAt"
                        FROM "job"
                        WHERE "status" = 'running' AND "claimExpiresAt" IS NOT NULL
                    ) AS wake_times
                    ORDER BY "wakeAt"
                    LIMIT 1
                    "#,
                )
                .fetch_optional(&jobs.db)
                .await;

                match next_run_at {
                    Ok(Some(run_at)) => {
                        // NOTE FOR ME: signed_duration_since here calculates run_at - current time (clock_now()) and gets how much it is left
                        // Then with tokio::time::sleep we sleep the worker until delay is finished, and then when delay is finished (meaning time has passed)
                        // and it should wake now, my worker wakes and claims the job. This way we do not need to wait for someone elses enqueue_job to run the next job.
                        // NOTE 2 FOR ME: We do not need to put enqueue_job here again, because when the timer finishes, tokio::select! complates and the worker loops back 
                        // at the start to run the claim query, which checks for ready pending jobs and expired running claims.
                        // A due job can still be locked by another worker. Avoid spinning while it finishes.
                        let delay = run_at.signed_duration_since(clock_now()).to_std().unwrap_or_default()
                            .max(std::time::Duration::from_millis(100));
                        
                        tokio::select! {
                            _ = jobs.wake.notified() => {},
                            _ = tokio::time::sleep(delay) => {},
                        }
                    }
                    Ok(None) => jobs.wake.notified().await,
                    Err(error) => {
                        eprintln!("[job worker] Failed to read the next scheduled job: {error}");
                        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                    }
                }

                println!("[job worker] Woke up. Checking Postgres for ready jobs.");
                continue;
            }
        };
    }
}
