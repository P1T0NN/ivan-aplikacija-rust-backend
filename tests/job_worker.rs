use std::{sync::Arc, time::Duration};

use rust_starting_template::features::jobs::{
    jobs_types::JobQueue, mutations::delete_successful_jobs::delete_successful_jobs,
    utils::run_worker::run_worker,
};
use sqlx::postgres::PgPoolOptions;
use tokio::{sync::Notify, time};

#[tokio::test]
async fn worker_resumes_claiming_jobs_after_a_query_error() {
    dotenvy::dotenv().ok();
    let database_url = std::env::var("DATABASE_URL").unwrap();
    let released = Arc::new(Notify::new());
    let connection_released = released.clone();
    let db = PgPoolOptions::new()
        .max_connections(1)
        .after_release(move |_, _| {
            let released = connection_released.clone();
            Box::pin(async move {
                released.notify_one();
                Ok(true)
            })
        })
        .connect(&database_url)
        .await
        .unwrap();

    {
        let mut connection = db.acquire().await.unwrap();
        // Shadows the real job table with an empty table missing the columns needed to claim a job.
        sqlx::raw_sql(r#"CREATE TEMP TABLE "job" ()"#)
            .execute(&mut *connection)
            .await
            .unwrap();
    }
    time::timeout(Duration::from_secs(5), released.notified())
        .await
        .expect("test setup should return the connection");

    let worker = tokio::spawn(run_worker(
        JobQueue::new(db.clone()),
        resend_rs::Resend::new("re_test"),
        "test@example.test".into(),
        None,
    ));
    time::timeout(Duration::from_secs(5), released.notified())
        .await
        .expect("the failed claim query should return the connection");

    // Restores the expected job schema on this connection and inserts a ready job with an unsupported type.
    sqlx::raw_sql(
        r#"
        DROP TABLE pg_temp."job";
        CREATE TEMP TABLE "job" (LIKE public."job" INCLUDING ALL);
        INSERT INTO pg_temp."job" ("jobType", "payload") VALUES ('unsupported_test_job', '{}');
        "#,
    )
    .execute(&db)
    .await
    .unwrap();

    // 30 seconds, because the worker makes several calls to a remote database before the error is saved.
    let completed = time::timeout(Duration::from_secs(30), async {
        loop {
            // Reads the last error for the test job without changing it.
            let last_error = sqlx::query_scalar!(r#"SELECT "lastError" FROM "job""#)
                .fetch_one(&db)
                .await
                .unwrap();

            if last_error.as_deref() == Some("Unknown job type: unsupported_test_job") {
                break;
            }
            time::sleep(Duration::from_millis(25)).await;
        }
    })
    .await;
    worker.abort();
    completed.expect("the same worker should claim the job and record its dispatch error");
}

#[tokio::test]
async fn cleanup_removes_only_old_successful_jobs() {
    dotenvy::dotenv().ok();
    let database_url = std::env::var("DATABASE_URL").unwrap();
    let db = PgPoolOptions::new()
        .max_connections(1)
        .after_connect(|connection, _| Box::pin(async move {
            // Give every test connection a temporary job table and seed all job statuses.
            sqlx::raw_sql(r#"
                CREATE TEMP TABLE "job" (LIKE public."job" INCLUDING ALL);
                INSERT INTO pg_temp."job" ("jobType", "payload", "status", "attemptCount",
                                          "finishedAt", "claimExpiresAt", "lastError")
                VALUES
                    ('old-success', '{}', 'success', 1, CURRENT_TIMESTAMP - INTERVAL '25 hours', NULL, NULL),
                    ('recent-success', '{}', 'success', 1, CURRENT_TIMESTAMP, NULL, NULL),
                    ('pending', '{}', 'pending', 0, NULL, NULL, NULL),
                    ('running', '{}', 'running', 1, NULL, CURRENT_TIMESTAMP, NULL),
                    ('failed', '{}', 'failed', 6, CURRENT_TIMESTAMP - INTERVAL '25 hours', NULL, 'test error');
                "#)
                .execute(connection)
                .await?;
            Ok(())
        }))
        .connect(&database_url)
        .await
        .unwrap();

    delete_successful_jobs(&db).await.unwrap();

    // Reads the remaining job types in alphabetical order without changing the table.
    let remaining = sqlx::query_scalar!(r#"SELECT "jobType" FROM "job" ORDER BY "jobType""#)
        .fetch_all(&db)
        .await
        .unwrap();
    assert_eq!(
        remaining,
        ["failed", "pending", "recent-success", "running"]
    );
}
