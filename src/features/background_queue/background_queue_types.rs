use std::pin::Pin;
use tokio::sync::mpsc;

// NOTE FOR ME: Future<Output = ()> means that the worker can await the task and gets () when it finishes
// dyn lets the queue accept different kinds of futures through that same type
// Box owns the future on the heap, so the queue can store a fixed-size pointer even when
// the futures have different sizes
// Pin keeps the future at a stable memory address while it runs. The queue can still move the pointer around
// Send + 'static means Tokio can move the task between threads, and the task can outlast the request that
// submitted it. 'static means it can't borrow a local variable that disappears when the request ends.
// It doesn't mean the task lives forever. Remember this all like:
// The queue stores work to run later, and that work needs to bring its inputs with it.
pub type BackgroundTask = Pin<Box<dyn Future<Output = ()> + Send + 'static>>;

#[derive(Clone)]
pub struct BackgroundQueue {
    // Tokio's sender already uses an Arc to share the channel with the receiver.
    // It also checks capacity, wakes the receiver, and handles a closed channel.
    // Cloning the sender gives us another handle to the same queue. I could build
    // myself this with Arc<Mutex<VecDeque<Task>>> , but tokio already has it
    // so i would be building something that has already been built within the crate
    pub sender: mpsc::Sender<BackgroundTask>
}

impl BackgroundQueue {
    pub fn new(sender: mpsc::Sender<BackgroundTask>) -> Self {
        Self {
            sender
        }
    }
}
