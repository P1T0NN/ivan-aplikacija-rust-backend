use serde_json::Value;
use sqlx::PgConnection;
use uuid::Uuid;

pub async fn dispatch_job(
    connection: &mut PgConnection,
    job_id: &Uuid,
    job_type: &str,
    payload: &Value,
) -> Result<(), String> {
    match job_type {
        unknown => Err(format!("Unknown job type: {unknown}")),
    }
}
