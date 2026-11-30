use std::time::Duration;

use rust_starting_template::features::background_queue::{
    background_queue_types::BackgroundQueue,
    utils::{
        fire_and_forget::fire_and_forget, run_background_queue_worker::run_background_queue_worker,
    },
};
use tokio::{
    sync::{mpsc, oneshot, oneshot::error::TryRecvError},
    time::timeout,
};

#[tokio::test]
async fn worker_runs_tasks_in_order_and_drains_the_queue_when_senders_are_dropped() {
    let (sender, receiver) = mpsc::channel(1);
    let queue = BackgroundQueue::new(sender);
    let worker = tokio::spawn(run_background_queue_worker(receiver));
    let (started, first_started) = oneshot::channel();
    let (release, wait_for_release) = oneshot::channel();

    fire_and_forget(
        queue.clone(),
        Box::pin(async move {
            started.send(()).unwrap();
            wait_for_release.await.unwrap();
        }),
    );
    timeout(Duration::from_secs(5), first_started)
        .await
        .unwrap()
        .unwrap();

    let (finished, mut second_finished) = oneshot::channel();
    fire_and_forget(
        queue.clone(),
        Box::pin(async move {
            finished.send(()).unwrap();
        }),
    );
    assert_eq!(second_finished.try_recv(), Err(TryRecvError::Empty));

    let (ran, mut rejected) = oneshot::channel();
    fire_and_forget(
        queue.clone(),
        Box::pin(async move {
            ran.send(()).unwrap();
        }),
    );
    assert_eq!(rejected.try_recv(), Err(TryRecvError::Closed));

    drop(queue);
    release.send(()).unwrap();
    timeout(Duration::from_secs(5), worker)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(second_finished.try_recv(), Ok(()));
}

#[test]
fn closed_queue_drops_the_submitted_task_immediately() {
    let (sender, receiver) = mpsc::channel(1);
    drop(receiver);
    let (ran, mut rejected) = oneshot::channel();

    fire_and_forget(
        BackgroundQueue::new(sender),
        Box::pin(async move {
            ran.send(()).unwrap();
        }),
    );

    assert_eq!(rejected.try_recv(), Err(TryRecvError::Closed));
}
