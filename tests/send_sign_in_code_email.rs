use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
    middleware::from_fn_with_state,
    routing::post,
};
use rust_starting_template::{
    features::auth::auth_types::JwksCache,
    features::{
        auth::auth_middleware::require_rust_api_secret,
        background_queue::background_queue_types::BackgroundQueue,
        jobs::jobs_types::JobQueue,
        resend::handlers::send_sign_in_code_email_endpoint::send_sign_in_code_email_endpoint,
    },
    state::AppState,
};
use serde_json::json;
use tower::ServiceExt;

const RUST_API_SECRET: &str = "test-rust-api-secret-at-least-32-chars";

// Same route and middleware as main.rs. None of these tests reach Resend: each request is
// rejected by the secret check or by validation before any email is sent.
fn app() -> Router {
    let db = sqlx::PgPool::connect_lazy("postgres://localhost:1/none").unwrap();
    let jobs = JobQueue::new(db.clone());
    let state = AppState {
        db,
        jwks: JwksCache::new("http://127.0.0.1:1".into()),
        ratelimit_cache: Default::default(),
        background_queue: BackgroundQueue::new(tokio::sync::mpsc::channel(1).0),
        jobs,
        r2: None,
        resend: resend_rs::Resend::new("re_test"),
        resend_from_email: "test@example.test".into(),
        stripe: None,
        rust_api_secret: RUST_API_SECRET.into(),
    };
    Router::new()
        .route("/internal/emails/sign-in-code", post(send_sign_in_code_email_endpoint))
        .route_layer(from_fn_with_state(state.clone(), require_rust_api_secret))
        .with_state(state)
}

fn request(authorization: Option<&str>, body: serde_json::Value) -> Request<Body> {
    let mut builder = Request::post("/internal/emails/sign-in-code").header(header::CONTENT_TYPE, "application/json");
    if let Some(value) = authorization {
        builder = builder.header(header::AUTHORIZATION, value);
    }
    builder.body(Body::from(body.to_string())).unwrap()
}

fn valid_body() -> serde_json::Value {
    json!({ "email": "user@example.test", "code": "004271", "expiresInMinutes": 5 })
}

#[tokio::test]
async fn rejects_requests_without_the_rust_api_secret() {
    let response = app().oneshot(request(None, valid_body())).await.unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn rejects_requests_with_a_wrong_rust_api_secret() {
    for authorization in ["Bearer wrong-secret", RUST_API_SECRET, "Basic test-rust-api-secret-at-least-32-chars"] {
        let response = app().oneshot(request(Some(authorization), valid_body())).await.unwrap();
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED, "{authorization}");
    }
}

#[tokio::test]
async fn rejects_an_invalid_body_before_sending() {
    let authorization = format!("Bearer {RUST_API_SECRET}");
    for body in [
        json!({ "email": "not-an-email", "code": "004271", "expiresInMinutes": 5 }),
        json!({ "email": "user@example.test", "code": "12345", "expiresInMinutes": 5 }),
        json!({ "email": "user@example.test", "code": "1234567", "expiresInMinutes": 5 }),
        json!({ "email": "user@example.test", "code": "12a456", "expiresInMinutes": 5 }),
        json!({ "email": "user@example.test", "code": "004271", "expiresInMinutes": 0 }),
        json!({ "email": "user@example.test", "code": "004271", "expiresInMinutes": 61 }),
    ] {
        let response = app().oneshot(request(Some(&authorization), body.clone())).await.unwrap();
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    }
}
