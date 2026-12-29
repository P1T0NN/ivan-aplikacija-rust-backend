use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode},
    routing::post,
};
use rust_starting_template::{
    features::auth::auth_types::JwksCache,
    errors::AppError,
    features::{
        background_queue::background_queue_types::BackgroundQueue,
        jobs::jobs_types::JobQueue,
        pagination::{
            pagination_config::PAGINATION_CONFIG,
            utils::{
                calculate_cursor_pagination::calculate_cursor_pagination,
                calculate_offset_pagination::calculate_offset_pagination,
            },
        },
        user::{
            handlers::fetch_users_endpoint::fetch_users_endpoint,
            queries::{fetch_users::fetch_users, fetch_users_cursor::fetch_users_cursor},
            user_types::FetchUsersRequest,
        },
        validation::validation_types::ValidatedJson,
    },
    state::AppState,
};
use serde_json::{Value, json};
use sqlx::{PgPool, postgres::PgPoolOptions};
use tower::ServiceExt;

#[test]
fn cursor_pagination_uses_the_last_returned_row_only_when_there_are_more_rows() {
    assert_eq!(
        calculate_cursor_pagination(vec![1, 2, 3], 2, |row| row.to_string()),
        (vec![1, 2], Some(String::from("2"))),
    );
    assert_eq!(
        calculate_cursor_pagination(vec![1, 2], 2, |_| panic!("no next cursor needed")),
        (vec![1, 2], None::<String>),
    );
}

#[test]
fn calculates_limit_and_offset_for_one_based_pages() {
    let min_page_size = i32::from(PAGINATION_CONFIG.min_page_size);
    let max_page_size = PAGINATION_CONFIG.max_page_size;
    let limit = i64::from(max_page_size);
    assert_eq!(
        calculate_offset_pagination(1, min_page_size).unwrap(),
        (i64::from(min_page_size), 0),
    );
    assert_eq!(
        calculate_offset_pagination(2, max_page_size).unwrap(),
        (limit, limit)
    );
    assert_eq!(
        calculate_offset_pagination(i32::MAX, max_page_size).unwrap(),
        (limit, 2_147_483_646 * limit),
    );
}

#[test]
fn reports_invalid_pagination_fields() {
    let max_page_size = PAGINATION_CONFIG.max_page_size;
    for (page, page_size, expected_fields) in [
        (0, max_page_size, &["page"][..]),
        (1, 0, &["pageSize"][..]),
        (1, max_page_size + 1, &["pageSize"][..]),
        (-1, max_page_size + 1, &["page", "pageSize"][..]),
    ] {
        let Err(AppError::Validation(errors)) = calculate_offset_pagination(page, page_size) else {
            panic!("expected a validation error for page {page} and page size {page_size}");
        };
        let actual_fields: Vec<_> = errors.iter().map(|error| error.field.as_str()).collect();
        assert_eq!(actual_fields, expected_fields);
    }
}

#[tokio::test]
async fn fetch_users_returns_the_requested_rows_and_total_even_for_an_empty_page() {
    let db = user_test_pool(3).await;

    let (users, total) = fetch_users(&db, 1, 1).await.unwrap();
    assert_eq!(users.len(), 1);
    assert_eq!(users[0].id.0, "0000000002");
    assert_eq!(users[0].image, None);
    assert_eq!(total, 3);

    let (users, total) = fetch_users(&db, 1, 3).await.unwrap();
    assert!(users.is_empty());
    assert_eq!(total, 3);
}

#[tokio::test]
async fn fetch_users_cursor_resumes_after_the_last_returned_user() {
    let page_size = PAGINATION_CONFIG.max_page_size;
    let db = user_test_pool(page_size + 1).await;
    let (users, cursor, total) = fetch_users_cursor(&db, None).await.unwrap();

    assert_eq!(users.len(), page_size as usize);
    assert_eq!(users[0].id.0, "0000000001");
    assert_eq!(total, i64::from(page_size + 1));
    let cursor = cursor.expect("first page has more users");
    assert_eq!(cursor, format!("{page_size:010}"));

    let (users, next_cursor, total) = fetch_users_cursor(&db, Some(&cursor)).await.unwrap();
    assert_eq!(users.len(), 1);
    assert_eq!(users[0].id.0, format!("{:010}", page_size + 1));
    assert_eq!(next_cursor, None);
    assert_eq!(total, i64::from(page_size + 1));
}

#[tokio::test]
async fn fetch_users_cursor_caps_the_total_at_100() {
    for (user_count, expected_total) in [(99, 99), (100, 100), (120, 100)] {
        let db = user_test_pool(user_count).await;
        let (_, _, total) = fetch_users_cursor(&db, None).await.unwrap();
        assert_eq!(total, expected_total, "{user_count} users");
    }
}

#[tokio::test]
async fn validated_json_rejects_an_invalid_page_before_the_handler_runs() {
    let app = Router::new().route(
        "/admin/users",
        post(|_: ValidatedJson<FetchUsersRequest>| async { StatusCode::NO_CONTENT }),
    );
    let request = Request::post("/admin/users")
        .header("content-type", "application/json")
        .body(Body::from(r#"{"page":0}"#))
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let body = to_bytes(response.into_body(), 64 * 1024).await.unwrap();
    let error: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(error["error"]["code"], "validation");
    assert_eq!(error["error"]["fields"][0]["field"], "page");
}

#[tokio::test]
async fn offset_users_handler_returns_the_page_size_and_next_page() {
    let page_size = PAGINATION_CONFIG.max_page_size;
    let db = user_test_pool(page_size + 1).await;
    let jobs = JobQueue::new(db.clone());
    let app = Router::new()
        .route("/admin/users", post(fetch_users_endpoint))
        .with_state(AppState {
            db,
            jwks: JwksCache::new("http://127.0.0.1:1".into()),
            ratelimit_cache: Default::default(),
            background_queue: BackgroundQueue::new(tokio::sync::mpsc::channel(1).0),
            jobs,
            r2: None,
            resend: resend_rs::Resend::new("re_test"),
            resend_from_email: "test@example.test".into(),
            stripe: None,
            rust_api_secret: "test-rust-api-secret-at-least-32-chars".into(),
        });
    for (page, rows, next_page) in [(1, page_size as usize, json!(2)), (2, 1, Value::Null)] {
        let request = Request::post("/admin/users")
            .header("content-type", "application/json")
            .body(Body::from(json!({"page": page}).to_string()))
            .unwrap();
        let response = app.clone().oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), 64 * 1024).await.unwrap();
        let offset: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(offset["pageSize"], page_size);
        assert_eq!(offset["total"], page_size + 1);
        assert_eq!(offset["users"].as_array().unwrap().len(), rows);
        assert_eq!(offset.get("nextPage"), Some(&next_page));
    }
}

async fn user_test_pool(user_count: i32) -> PgPool {
    dotenvy::dotenv().ok();
    let database_url = std::env::var("DATABASE_URL").unwrap();
    PgPoolOptions::new()
        .max_connections(1)
        .after_connect(move |connection, _| {
            Box::pin(async move {
                // Creates a temporary user table on this connection and returns execution status.
                sqlx::raw_sql(r#"CREATE TEMP TABLE "user" (LIKE public."user")"#)
                    .execute(&mut *connection)
                    .await?;

                // Inserts numbered users into the temporary table and returns execution status.
                sqlx::query!(
                    r#"
                    INSERT INTO "user" ("id", "name", "email", "emailVerified", "image", "createdAt", "updatedAt")
                    SELECT id, id, id || '@example.test', true, NULL, TIMESTAMPTZ '2026-01-01 00:00:00+00', TIMESTAMPTZ '2026-01-01 00:00:00+00'
                    FROM (SELECT LPAD(number::text, 10, '0') AS id FROM generate_series($1::int, 1, -1) AS number) AS fixture
                    "#,
                    user_count,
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
