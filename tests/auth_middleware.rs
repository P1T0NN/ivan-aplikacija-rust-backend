use axum::{
    Router, body::Body, extract::Request, http::StatusCode, middleware::from_fn_with_state,
    routing::get,
};
use rust_starting_template::{
    features::auth::auth_types::JwksCache,
    features::{
        auth::auth_middleware::require_authenticated,
        background_queue::background_queue_types::BackgroundQueue,
        jobs::jobs_types::JobQueue,
    },
    state::AppState,
};
use tower::ServiceExt;

#[tokio::test]
async fn authentication_rejects_requests_without_a_session() {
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
        rust_api_secret: "test-rust-api-secret-at-least-32-chars".into(),
    };
    let app = Router::new()
        .route("/", get(|| async { StatusCode::NO_CONTENT }))
        .route_layer(from_fn_with_state(state, require_authenticated));

    let response = app.oneshot(Request::new(Body::empty())).await.unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}
