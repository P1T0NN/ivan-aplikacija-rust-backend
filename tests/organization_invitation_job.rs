use std::{net::Ipv4Addr, time::Duration};

use axum::{
    Json, Router,
    http::{HeaderMap, StatusCode},
    routing::post,
};
use rust_starting_template::features::{
    jobs::{jobs_types::JobQueue, utils::run_worker::run_worker},
    organizations::mutations::create_organization_invitation::create_organization_invitation,
    translations::translations_types::Locale,
    user::user_types::UserId,
};
use serde_json::json;
use sqlx::{PgPool, postgres::PgPoolOptions};
use tokio::{net::TcpListener, sync::mpsc, time};
use uuid::Uuid;

const ORGANIZATION_ID: Uuid = Uuid::from_u128(1);

#[tokio::test]
async fn invitation_job_is_retried_with_the_same_key_after_resend_fails() {
    // A fake Resend server: reports the idempotency key of every email it gets, and answers with what `answers` holds.
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap(); // Port 0 selects an unused port.
    let base_url = format!("http://{}", listener.local_addr().unwrap());
    let (sent, mut keys) = mpsc::unbounded_channel();
    let answers = std::sync::Arc::new(std::sync::Mutex::new(vec![StatusCode::OK, StatusCode::INTERNAL_SERVER_ERROR]));
    let stub = Router::new().route(
        "/emails",
        post(move |headers: HeaderMap| async move {
            sent.send(headers["idempotency-key"].to_str().unwrap().to_owned()).unwrap();
            // pop takes the last one: the first request fails, the second one works.
            let status = answers.lock().unwrap().pop().unwrap();
            (status, Json(json!({ "id": "00000000-0000-0000-0000-000000000009" })))
        }),
    );
    let stub_task = tokio::spawn(async move { axum::serve(listener, stub).await.unwrap() });
    let resend = resend_rs::Resend::with_config(
        resend_rs::ConfigBuilder::new("re_test").base_url(base_url.parse().unwrap()).build(),
    );

    let db = invitation_test_pool().await;
    let jobs = JobQueue::new(db.clone());

    // An email without an account gets the same answer, and its job finishes without sending anything.
    for email in ["nobody@example.test", "invited@example.test"] {
        create_organization_invitation(
            &db, &jobs, UserId("owner".into()), ORGANIZATION_ID, email.into(), Locale::En,
        )
        .await
        .unwrap();
    }

    let worker = tokio::spawn(run_worker(jobs.clone(), resend, "test@example.test".into(), None));

    // The first attempt fails: the job waits for its retry, and the invitation is not saved.
    wait_for_statuses(&db, &["pending 1", "success 1"]).await;
    let first_key = keys.recv().await.unwrap();
    assert_eq!(invitation_count(&db).await, 0);

    // Moves the retry from one minute later to now. Changes the one waiting job. Returns its id.
    let job_id = sqlx::query_scalar!(
        r#"UPDATE "job" SET "runAt" = now() - INTERVAL '1 minute' WHERE "status" = 'pending' RETURNING "id""#
    )
    .fetch_one(&db)
    .await
    .unwrap();
    jobs.wake.notify_one();

    // The second attempt works: the invitation is saved, and Resend got the same key again.
    wait_for_statuses(&db, &["success 1", "success 2"]).await;
    assert_eq!(invitation_count(&db).await, 1);
    assert_eq!(first_key, format!("{job_id}:invitation-email"));
    assert_eq!(keys.recv().await.unwrap(), first_key);
    assert!(keys.try_recv().is_err(), "only the invited user should get an email");

    worker.abort();
    stub_task.abort();
}

/// Waits until the jobs have exactly these statuses and attempt counts, sorted by text.
async fn wait_for_statuses(db: &PgPool, expected: &[&str]) {
    // 30 seconds, because the worker makes several calls to a remote database for every job.
    time::timeout(Duration::from_secs(30), async {
        loop {
            // Reads every job's status and attempt count as one text, like "success 1", sorted. Changes nothing.
            let statuses = sqlx::query_scalar!(
                r#"SELECT "status"::text || ' ' || "attemptCount" AS "status!" FROM "job" ORDER BY 1"#
            )
            .fetch_all(db)
            .await
            .unwrap();

            if statuses == expected {
                break;
            }
            time::sleep(Duration::from_millis(25)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("the jobs should become {expected:?}"));
}

async fn invitation_count(db: &PgPool) -> i64 {
    // Counts the invitations sent to invited@example.test. Changes nothing.
    sqlx::query_scalar!(
        r#"SELECT COUNT(*) AS "count!" FROM "organizationInvitation" WHERE "email" = 'invited@example.test'"#
    )
    .fetch_one(db)
    .await
    .unwrap()
}

/// One organization owned by "owner". "invited" has an account but is not a member.
async fn invitation_test_pool() -> PgPool {
    dotenvy::dotenv().ok();
    let database_url = std::env::var("DATABASE_URL").unwrap();
    PgPoolOptions::new()
        .max_connections(1)
        .after_connect(|connection, _| {
            Box::pin(async move {
                // Creates empty temporary copies of the tables, which hide the real ones on this connection, and fills
                // them with the organization described above.
                sqlx::raw_sql(
                    r#"
                    CREATE TEMP TABLE "job" (LIKE public."job" INCLUDING ALL);
                    CREATE TEMP TABLE "user" (LIKE public."user" INCLUDING ALL);
                    CREATE TEMP TABLE "organization" (LIKE public."organization" INCLUDING ALL);
                    CREATE TEMP TABLE "organizationRole" (LIKE public."organizationRole" INCLUDING ALL);
                    CREATE TEMP TABLE "organizationRolePermission" (LIKE public."organizationRolePermission" INCLUDING ALL);
                    CREATE TEMP TABLE "organizationMember" (LIKE public."organizationMember" INCLUDING ALL);
                    CREATE TEMP TABLE "organizationInvitation" (LIKE public."organizationInvitation" INCLUDING ALL);

                    INSERT INTO pg_temp."user" ("id", "name", "email", "emailVerified", "createdAt", "updatedAt")
                    SELECT id, id, id || '@example.test', true, now(), now()
                    FROM unnest(ARRAY['owner', 'invited']) AS id;

                    INSERT INTO pg_temp."organization" ("id", "name", "slug")
                    VALUES ('00000000-0000-0000-0000-000000000001', 'Test', 'test');

                    INSERT INTO pg_temp."organizationRole" ("id", "organizationId", "name", "isOwner", "isDefault")
                    VALUES ('00000000-0000-0000-0000-000000000002', '00000000-0000-0000-0000-000000000001', 'Owner', true, false);

                    INSERT INTO pg_temp."organizationMember" ("organizationId", "userId", "roleId")
                    VALUES ('00000000-0000-0000-0000-000000000001', 'owner', '00000000-0000-0000-0000-000000000002');
                    "#,
                )
                .execute(connection)
                .await?;
                Ok(())
            })
        })
        .connect(&database_url)
        .await
        .unwrap()
}
