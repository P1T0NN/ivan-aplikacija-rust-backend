use std::time::Duration;

use axum::{extract::State, http::StatusCode};
use tokio::time::timeout;

use crate::{errors::AppResult, state::AppState};

pub async fn readiness(State(state): State<AppState>) -> AppResult<StatusCode> {
    // Runs a read-only probe and returns whether PostgreSQL executed it.
    let probe = sqlx::query!("SELECT 1 AS ready").fetch_one(&state.db);
    let status = match timeout(Duration::from_secs(2), probe).await {
        Ok(Ok(_)) => StatusCode::OK,
        Ok(Err(_)) | Err(_) => StatusCode::SERVICE_UNAVAILABLE,
    };
    Ok(status)
}
