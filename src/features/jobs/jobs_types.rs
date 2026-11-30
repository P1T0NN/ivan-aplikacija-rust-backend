use std::sync::Arc;

use chrono::{DateTime, Utc};
use sqlx::PgPool;
use tokio::sync::Notify;
use uuid::Uuid;
use serde_json::Value;

pub struct JobsConfig {
    pub normal_retry_time_in_minutes: i32,
    pub last_retry_time_in_minutes: i32
}

#[derive(Clone)]
pub struct JobQueue {
    pub db: PgPool,
    pub wake: Arc<Notify>
}

impl JobQueue {
    pub fn new(db: PgPool) -> Self {
        Self {
            db,
            wake: Arc::new(Notify::new())
        }
    }
}

#[derive(Debug, sqlx::Type)]
#[sqlx(type_name = "\"jobStatus\"", rename_all = "lowercase")]
pub enum JobStatus {
    Pending,
    Failed,
    Success,
    Running
}

pub struct Job {
    pub id: Uuid,
    pub job_type: String,
    pub payload: Value,
    pub status: JobStatus,
    pub attempt_count: i32,
    pub run_at: DateTime<Utc>,
    pub claim_expires_at: DateTime<Utc>,
    pub last_error: String,
    pub created_at: DateTime<Utc>,
    pub finished_at: DateTime<Utc>
}
