use std::net::Ipv4Addr;

use axum::{
    Router,
    body::{Body, Bytes, to_bytes},
    extract::Path,
    http::{HeaderMap, Request, StatusCode, header},
    routing::put,
};
use image::{ExtendedColorType, ImageEncoder, codecs::png::PngEncoder};
use rust_starting_template::{
    env_config::R2Config,
    features::{
        background_queue::background_queue_types::BackgroundQueue,
        jobs::jobs_types::JobQueue,
        uploads::{
            r2_storage::R2Storage, upload_routes::upload_routes, uploads_config::UPLOADS_CONFIG,
        },
    },
    state::AppState,
};
use sqlx::{PgPool, postgres::PgPoolOptions};
use tokio::{net::TcpListener, sync::mpsc};
use tower::ServiceExt;

mod support;

use support::jwt::{test_jwks_cache, token_for};

#[tokio::test]
async fn upload_route_validates_input_and_stores_optimized_webp() {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap(); // Port 0 selects an unused port.
    let endpoint_url = format!("http://{}", listener.local_addr().unwrap());
    let (upload, mut uploaded) = mpsc::unbounded_channel();
    let stub = Router::new().route(
        "/test-bucket/{key}",
        put(
            move |Path(key): Path<String>, headers: HeaderMap, body: Bytes| async move {
                upload.send((key, headers, body)).unwrap();
                StatusCode::OK
            },
        ),
    );
    let stub_task = tokio::spawn(async move { axum::serve(listener, stub).await.unwrap() });

    let db = session_test_pool().await;
    let jobs = JobQueue::new(db.clone());
    let state = AppState {
        db,
        jwks: test_jwks_cache(),
        ratelimit_cache: Default::default(),
        background_queue: BackgroundQueue::new(mpsc::channel(1).0), // 1 unused queue slot.
        jobs,
        r2: None,
        resend: resend_rs::Resend::new("re_test"),
        resend_from_email: "test@example.test".into(),
        stripe: None,
        rust_api_secret: "test-rust-api-secret-at-least-32-chars".into(),
    };
    let disabled = upload_routes(&state).with_state(state.clone());
    let mut state = state;
    state.r2 = Some(R2Storage::new(R2Config {
        endpoint_url,
        bucket_name: "test-bucket".into(),
        access_key_id: "test-access-key".into(),
        secret_access_key: "test-secret-key".into(),
    }));
    let app = upload_routes(&state).with_state(state);

    let authorization = format!("Bearer {}", token_for("upload-user", None));

    let anonymous = app
        .clone()
        .oneshot(upload_request(None, &[]))
        .await
        .unwrap();
    assert_eq!(anonymous.status(), StatusCode::UNAUTHORIZED);
    let unavailable = disabled
        .oneshot(upload_request(Some(&authorization), &[]))
        .await
        .unwrap();
    assert_eq!(unavailable.status(), StatusCode::SERVICE_UNAVAILABLE);

    let mut png = Vec::new();
    let (width, height) = (1, 1); // A 1 × 1 pixel fixture.
    let pixel = [0, 0, 0]; // One black RGB pixel, with each channel at zero.
    PngEncoder::new(&mut png)
        .write_image(&pixel, width, height, ExtendedColorType::Rgb8)
        .unwrap();

    let oversized = vec![b'x'; UPLOADS_CONFIG.max_input_bytes + 1]; // 1 byte beyond the image limit.
    let oversized_body =
        vec![b'x'; UPLOADS_CONFIG.max_input_bytes + UPLOADS_CONFIG.max_multipart_overhead_bytes];
    for (fields, status) in [
        (&[][..], StatusCode::BAD_REQUEST),
        (
            &[("image", b"invalid".as_slice())][..],
            StatusCode::BAD_REQUEST,
        ),
        (
            &[("image", png.as_slice()), ("image", png.as_slice())][..],
            StatusCode::BAD_REQUEST,
        ),
        (
            &[("image", oversized.as_slice())][..],
            StatusCode::PAYLOAD_TOO_LARGE,
        ),
        (
            &[("image", oversized_body.as_slice())][..],
            StatusCode::PAYLOAD_TOO_LARGE,
        ),
    ] {
        let response = app
            .clone()
            .oneshot(upload_request(Some(&authorization), fields))
            .await
            .unwrap();
        assert_eq!(response.status(), status);
    }
    assert!(matches!(
        uploaded.try_recv(),
        Err(mpsc::error::TryRecvError::Empty)
    ));

    let response = app
        .oneshot(upload_request(Some(&authorization), &[("image", &png)]))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::CREATED);
    let json = to_bytes(response.into_body(), UPLOADS_CONFIG.max_input_bytes)
        .await
        .unwrap();
    let json: serde_json::Value = serde_json::from_slice(&json).unwrap();
    let (key, headers, bytes) = uploaded.try_recv().unwrap();
    assert_eq!(json["objectKey"], key);
    assert!(key.ends_with(".webp"));
    assert_eq!(headers[header::CONTENT_TYPE], "image/webp");
    assert!(
        headers[header::AUTHORIZATION]
            .to_str()
            .unwrap()
            .contains("/auto/s3/aws4_request")
    );
    assert!(!headers.contains_key("x-amz-checksum-crc32"));
    let image = webp::Decoder::new(&bytes).decode().unwrap();
    assert_eq!((image.width(), image.height()), (width, height));
    stub_task.abort();
}

fn upload_request(authorization: Option<&str>, fields: &[(&str, &[u8])]) -> Request<Body> {
    let mut body = Vec::new();
    for (name, bytes) in fields {
        body.extend_from_slice(
            format!("--upload-test\r\nContent-Disposition: form-data; name=\"{name}\"; filename=\"input.png\"\r\n\r\n").as_bytes(),
        );
        body.extend_from_slice(bytes);
        body.extend_from_slice(b"\r\n");
    }
    body.extend_from_slice(b"--upload-test--\r\n");
    let mut request = Request::post("/uploads").header(
        header::CONTENT_TYPE,
        "multipart/form-data; boundary=upload-test",
    );
    if let Some(authorization) = authorization {
        request = request.header(header::AUTHORIZATION, authorization);
    }
    request.body(Body::from(body)).unwrap()
}

async fn session_test_pool() -> PgPool {
    dotenvy::dotenv().ok();
    let database_url = std::env::var("DATABASE_URL").unwrap();
    PgPoolOptions::new()
        .max_connections(1) // 1 database connection for the temporary auth tables.
        .after_connect(|connection, _| Box::pin(async move {
            // Creates temporary auth tables, inserts an upload session, and returns execution status.
            sqlx::raw_sql(r#"
                CREATE TEMP TABLE "user" ("id" text PRIMARY KEY);
                CREATE TEMP TABLE "session" ("token" text PRIMARY KEY, "userId" text NOT NULL, "expiresAt" timestamptz NOT NULL);
                INSERT INTO pg_temp."user" ("id") VALUES ('upload-user');
                INSERT INTO pg_temp."session" ("token", "userId", "expiresAt")
                VALUES ('upload-session', 'upload-user', TIMESTAMPTZ 'infinity');
                "#)
                .execute(connection)
                .await?;
            Ok(())
        }))
        .connect(&database_url)
        .await
        .unwrap()
}
