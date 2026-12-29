use std::time::Duration;

use axum::{http::StatusCode, response::IntoResponse};
use rust_starting_template::{
    errors::AppError,
    features::jobs::{jobs_types::JobQueue, utils::run_worker::run_worker},
};
use serde_json::json;
use sqlx::postgres::PgPoolOptions;
use tokio::{sync::mpsc, time::timeout};

#[tokio::test]
async fn reports_internal_http_errors_and_terminal_job_failures_only() {
    let (sent, mut events) = mpsc::unbounded_channel();
    let options = posthog::ClientOptionsBuilder::default()
        .api_key("phc_test".to_owned())
        .host("http://127.0.0.1:1")
        .flush_interval_ms(25_u64)
        .before_send(move |event| {
            sent.send(event).unwrap();
            None
        })
        .build()
        .unwrap();
    posthog::init_global(options).await.unwrap();

    assert_eq!(
        AppError::Unauthorized.into_response().status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        AppError::internal("private-error-detail")
            .into_response()
            .status(),
        StatusCode::INTERNAL_SERVER_ERROR
    );
    let http_error = timeout(Duration::from_secs(5), events.recv())
        .await
        .unwrap()
        .unwrap();
    let exception = &http_error.properties()["$exception_list"][0];
    assert_eq!(exception["value"], "Internal HTTP error");
    assert!(!format!("{:?}", http_error.properties()).contains("private-error-detail"));

    dotenvy::dotenv().ok();
    let db = PgPoolOptions::new()
        .max_connections(1)
        .connect(&std::env::var("DATABASE_URL").unwrap())
        .await
        .unwrap();

    // Creates isolated job rows for a normal retry, an exhausted retry, and an expired final claim.
    sqlx::raw_sql(
        r#"
        CREATE TEMP TABLE "job" (LIKE public."job" INCLUDING ALL);
        INSERT INTO pg_temp."job"
            ("id", "jobType", "payload", "status", "attemptCount", "runAt", "claimExpiresAt")
        VALUES
            ('00000000-0000-0000-0000-000000000001', 'retryable', '{}', 'pending', 0,
                CURRENT_TIMESTAMP - INTERVAL '2 minutes', NULL),
            ('00000000-0000-0000-0000-000000000002', 'exhausted', '{"private":"payload-detail"}',
                'pending', 5, CURRENT_TIMESTAMP - INTERVAL '1 minute', NULL),
            ('00000000-0000-0000-0000-000000000003', 'expired', '{}', 'running', 6,
                CURRENT_TIMESTAMP - INTERVAL '2 minutes', CURRENT_TIMESTAMP - INTERVAL '1 minute');
        "#,
    )
    .execute(&db)
    .await
    .unwrap();

    let worker = tokio::spawn(run_worker(
        JobQueue::new(db.clone()),
        resend_rs::Resend::new("re_test"),
        "test@example.test".into(),
        None,
    ));
    let mut reports = Vec::new();
    for _ in 0..2 {
        reports.push(
            timeout(Duration::from_secs(5), events.recv())
                .await
                .unwrap()
                .unwrap(),
        );
    }
    reports.sort_by_key(|event| event.properties()["job_id"].to_string());
    for (event, (id, job_type, message)) in reports.iter().zip([
        (
            "00000000-0000-0000-0000-000000000002",
            "exhausted",
            "Job exhausted its retry attempts",
        ),
        (
            "00000000-0000-0000-0000-000000000003",
            "expired",
            "Final attempt claim expired",
        ),
    ]) {
        let properties = event.properties();
        assert_eq!(properties["job_id"], id);
        assert_eq!(properties["job_type"], job_type);
        assert_eq!(properties["attempt_count"], json!(6));
        assert_eq!(properties["$exception_list"][0]["value"], message);
        assert!(!format!("{properties:?}").contains("payload-detail"));
    }

    // Checks the persisted status of the retried job and both terminal jobs without changing them.
    let statuses =
        sqlx::query_scalar!(r#"SELECT "status"::text AS "status!" FROM "job" ORDER BY "id""#)
            .fetch_all(&db)
            .await
            .unwrap();
    assert_eq!(statuses, ["pending", "failed", "failed"]);
    assert!(
        timeout(Duration::from_millis(200), events.recv())
            .await
            .is_err()
    );

    worker.abort();
    posthog::shutdown().await;
}
