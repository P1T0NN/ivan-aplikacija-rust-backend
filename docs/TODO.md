# Background queue TODO

- [x] Finish startup wiring. Create one bounded in-memory channel in `main`, put its sender in `AppState`, and give its receiver to the background worker. Update the test fixtures that construct `AppState`.
- [x] Add `fire_and_forget`. It makes one immediate submission attempt and returns without a status. If the queue is full or closed, it logs the rejection and drops the task.
- [x] Run the shared worker. It should await one task at a time, move on to the next when it finishes, and exit cleanly when all senders are gone and the queue is empty.
- [x] Verify with a small test task. Confirm submission returns even while the task is waiting, the worker eventually runs it, and a full or closed queue rejects work immediately.

See [Background queues system design](BackgroundQueuesSystemDesign.md).
