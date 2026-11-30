use tokio::sync::mpsc;

use crate::features::background_queue::background_queue_types::BackgroundTask;

pub async fn run_background_queue_worker(
    mut receiver: mpsc::Receiver<BackgroundTask>
) {
    // Queue empty: receiver.recv().await pauses the worker. It uses no CPU while waiting and leaves the runtime free to run other work.
    // Task arrives: Tokio wakes the worker. recv() returns Some(task), and task.await runs that task to completion. Then the loop goes back for the next one.
    // All senders dropped and the queue empty: recv() returns None, so the loop ends.
    while let Some(task) = receiver.recv().await {
        task.await
    }
}