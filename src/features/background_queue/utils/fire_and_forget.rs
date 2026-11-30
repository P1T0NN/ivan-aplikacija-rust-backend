use std::{io::{self, Write}, time::Instant};

use tokio::sync::mpsc::error::TrySendError;

use crate::features::background_queue::{background_queue_types::{BackgroundQueue, BackgroundTask}};

pub fn fire_and_forget(
    background_queue: BackgroundQueue,
    task: BackgroundTask
) {
    let submitted_at = Instant::now();
    
    let task: BackgroundTask = Box::pin(async move {
        let started_at = Instant::now();
        task.await;
        let finished_at = Instant::now();

        let _ = writeln!(
            io::stdout(),
            "[background queue] Task finished. wait_ms={} run_ms={} total_ms={}",
            started_at.duration_since(submitted_at).as_millis(),
            finished_at.duration_since(started_at).as_millis(),
            finished_at.duration_since(submitted_at).as_millis(),
        );
    });

    match background_queue.sender.try_send(task) {
        Ok(()) => (),
        Err(TrySendError::Full(_)) => eprintln!("Queue is full, cannot add more to the queue!"),
        // Closed means the channel has stopped accepting new tastks. It can happen if receiver was dropped or closed on purpose.
        // How I built it is, worker owns receiver. If the worker panics or is cancelled while AppState holds the sender, the next
        // fire_and_forget gets Closed even if queue had the room.
        Err(TrySendError::Closed(_)) => eprintln!("Queue is closed, cannot add to queue!"),
    };
}
