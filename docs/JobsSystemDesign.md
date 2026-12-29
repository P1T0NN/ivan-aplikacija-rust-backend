# Jobs system design

The template will use a PostgreSQL-backed job queue under `src/features/jobs/`. The application starts a Tokio worker that runs queued jobs and retries failures. Saving each job in PostgreSQL lets pending work and retry times survive an application restart.

## Enqueue and run

1. The caller passes a supported job type and its inputs to `enqueue_job`.
2. `enqueue_job` saves the job as `pending` with zero attempts and a `runAt` of now. After the insert commits, it wakes the worker and returns the job ID.
3. The worker claims the job as soon as it has capacity. Claiming atomically sets the status to `running`, increments the attempt count, and records a claim expiry.
4. The worker calls the function for that job type after committing the claim. The worker also checks PostgreSQL at startup and periodically so a missed wake-up or restart still allows due jobs to run.
5. A successful attempt sets the status to `success` and records when the job finished. A failed attempt records the error and follows the schedule below.

When a job must be saved together with another change, call `enqueue_job_in_transaction` with that transaction, and wake the worker after the commit (`jobs.wake.notify_one()`). Then neither is ever saved alone. Example: `archive_organization`.

The first attempt is eligible immediately. The caller can continue as soon as the job is saved, and the worker runs the job in the background.

## Retry schedule

Each job gets at most six attempts. Retry delays start when the previous attempt fails.

| Attempt | When it can start | If it fails |
| --- | --- | --- |
| 1 | As soon as the job is enqueued | Retry in 1 minute |
| 2 | 1 minute after attempt 1 fails | Retry in 1 minute |
| 3 | 1 minute after attempt 2 fails | Retry in 1 minute |
| 4 | 1 minute after attempt 3 fails | Retry in 1 minute |
| 5 | 1 minute after attempt 4 fails | Retry in 30 minutes |
| 6 | 30 minutes after attempt 5 fails | Mark the job `failed` |

Scheduling a retry changes the job back to `pending` and sets its next `runAt`. A success on any attempt ends the job immediately. A job that fails its sixth attempt stays `failed` and is available for manual inspection.

## Restarts and interrupted attempts

The job record keeps its ID, type, inputs, status, attempt count, next run time, claim expiry, last error, and creation and finish times. Keep the error details needed for investigation and omit credentials and other secrets from the stored data.

The worker treats an expired claim as an interrupted attempt and applies the same retry schedule using the claim expiry as the failure time. A worker can record an outcome only for the claim it still owns. This keeps a late completion from overwriting a newer attempt.

A worker can crash after doing the work but before recording success. Design job functions so running them again does not duplicate their effects. For example, use the same job ID as the idempotency key for an external operation when the provider supports it.

## Daily cleanup

A scheduled cleanup runs at startup and every 24 hours thereafter. It deletes successful jobs that finished at least 24 hours ago. The startup sweep catches up after a restart and keeps recent successes available for inspection. Pending and running jobs remain available for the worker. Failed jobs stay in PostgreSQL with their last error and attempt count until an operator investigates and manually deletes them.

## How this compares to existing job queues

This is a conventional durable background job queue. Established libraries support bounded attempts, delayed retries, and separate retention policies for successful and failed jobs. The template chooses a specific six-attempt schedule and a daily cleanup. [BullMQ retry policies](https://docs.bullmq.io/guide/retrying-failing-jobs) · [BullMQ job retention](https://docs.bullmq.io/guide/workers/auto-removal-of-jobs)
