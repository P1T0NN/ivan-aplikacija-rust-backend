# Background queues system design

Both queues let the caller continue while a worker performs the background task. Choose based on what the caller can wait for and whether the task must survive a restart.

| Queue | What the caller waits for | What happens if the app restarts |
| --- | --- | --- |
| Shared in-memory queue | An immediate submission attempt | Work still in memory can be lost |
| PostgreSQL job queue | PostgreSQL to save the job | Saved jobs survive and can be retried |

## Best-effort work

Create one bounded in-memory queue in `main`. Features share its sender through `AppState`. The queue exposes `fire_and_forget` for best-effort tasks that own the inputs they need. It makes one immediate submission attempt using Tokio's `try_send`, then returns without reporting a status to the caller. One background worker runs accepted tasks one at a time while callers continue their core work.

Up to 64 tasks can wait while one runs. A slow task delays all tasks behind it, including tasks from other features.

If the queue is full or closed, `fire_and_forget` logs the rejection and drops the task. Callers can continue immediately. They never wait for queue space, task completion, or a PostgreSQL fallback. Each accepted task handles its own write and any errors from it.

The queue has no automatic retries. Retrying in the shared worker would delay queued work, and an in-memory retry would still be lost on a crash. A task that panics can stop the worker and cause later submissions to be rejected as closed.

On Ctrl+C or Unix SIGTERM, the HTTP server lets active requests finish, then `main` waits for the worker to finish accepted tasks. There is no drain timeout, so a stuck task can delay shutdown. A crash or forced stop can interrupt running work and discard pending tasks.

For example, `record_audit_event` can submit an audit insert after a core mutation commits, and the users feature can submit a nonessential last-seen update. Both use the same queue and worker. See [Audit logs system design](AuditLogsSystemDesign.md).

## Work that must survive a restart

Use the existing PostgreSQL jobs system for background mutations whose loss would matter. The caller awaits `enqueue_job` so it knows whether the job was saved. The worker then claims and runs the job independently. It retries failures and marks the job failed after the last attempt. A job can run again if the worker crashes after doing the work but before recording success, so job handlers need to tolerate repeat execution. See [Jobs system design](JobsSystemDesign.md).

# FUTURE CHANGES AS USER GROWS

Start at **64 waiting tasks per instance**. Change the number in [main.rs](../src/main.rs). Use the logs during your busiest traffic to decide when to change it. Even a small user base can fill the queue if many requests submit tasks at once.

## Measure without waiting in the request

`fire_and_forget` logs one timing line for each task that finishes. For example, `wait_ms=20 run_ms=80 total_ms=100` means the task waited 20 ms, ran for 80 ms, and finished 100 ms after it was submitted. The request captures a timestamp, wraps the task, and tries to enqueue it immediately. The worker writes the timing log after the task finishes, while the request can continue.

## When to raise or lower the limit

| What you see | What to change |
| --- | --- |
| You see `Queue is full` during short bursts on two separate busy days, and the worker catches up between bursts. | Try **64 → 128**. If it happens again at 128, try **128 → 256**. Keep the increase only if a test at your busiest traffic level stops the drops and at least 95 out of every 100 tasks finish in one second or less (`total_ms <= 1000`). |
| You raised the limit and saw no `Queue is full` messages for a week that included your normal busy days. | Test one step down (**256 → 128** or **128 → 64**) at your busiest traffic level. Keep the smaller limit if the test drops no tasks. If full-queue drops return after you lower it, restore the previous limit. |
| The queue stays full, tasks regularly take over a second to finish, or short bursts still fill it at 256. | Keep the current limit and use `wait_ms` and `run_ms` to see where the time goes. The worker may need to finish tasks faster before a bigger buffer will help. |

If you're at 64 and have no recurring drops, leave it at 64. A `Queue is closed` message means the worker is unavailable. Check the worker if you see that message.

## Vercel Hobby

Vercel Functions can scale to zero, and this queue lives in the memory of one instance. A detached worker can lose queued work after a response even if individual tasks usually finish in under a second. Keep this queue for best-effort work. For a job that must survive shutdown, save it in PostgreSQL before responding and arrange for a consumer to be invoked independently of the original request. [Vercel Functions lifecycle](https://vercel.com/docs/functions#how-the-vercel-functions-lifecycle-works) · [Vercel Rust runtime](https://vercel.com/docs/functions/runtimes/rust)
