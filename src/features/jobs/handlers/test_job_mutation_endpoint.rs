use axum::{Extension, http::StatusCode};
use serde_json::json;

use crate::{
    clock::clock_utils::clock_now,
    errors::AppResult,
    features::jobs::{jobs_types::JobQueue, utils::enqueue_job::enqueue_job},
};

pub async fn test_job_mutation_endpoint(
    Extension(jobs): Extension<JobQueue>,
) -> AppResult<StatusCode> {
    match enqueue_job(&jobs, None, None, "test_job_mutation".into(), json!({}), clock_now()).await {
        Ok(()) => Ok(StatusCode::ACCEPTED),
        Err(error) => Err(error.into()),
    }
}
