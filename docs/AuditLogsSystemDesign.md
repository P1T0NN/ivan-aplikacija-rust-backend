# Audit logs system design

## Caller interface

`record_audit_event` accepts one event describing the actor, the action, and the target. For example, an administrator with ID `23` updated user `42`. The audit module adds the timestamp when it receives the event and submits the database write to the [shared in-memory queue](BackgroundQueuesSystemDesign.md).

## Write path

1. The core mutation commits and submits the audit event.
2. The audit module submits a write task to the shared queue. The submission returns immediately, so the mutation can return its result while the write is still queued.
3. The shared worker runs the task, which saves the event to Postgres.

If the queue is full or closed, the queue records the rejected submission. The completed mutation still succeeds.

## Delivery guarantee

Delivery is best effort. If the process crashes after the mutation commits and before the background writer saves the event, that audit entry can be lost.

If every successful mutation must have a durable audit record, the mutation has to wait for a durable write. Writing the audit record in the same Postgres transaction would make the update and its audit record commit together.
