use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode},
    routing::get,
};
use rust_starting_template::{
    features::auth::auth_types::JwksCache,
    features::{
        background_queue::background_queue_types::BackgroundQueue, health::readiness::readiness,
        jobs::jobs_types::JobQueue,
    },
    state::AppState,
};
use sqlx::PgPool;
use tokio::sync::mpsc;
use tower::ServiceExt;

#[tokio::test]
async fn readiness_reflects_postgres_availability() {
    dotenvy::dotenv().ok();
    let db = PgPool::connect(&std::env::var("DATABASE_URL").unwrap())
        .await
        .unwrap();
    let jobs = JobQueue::new(db.clone());
    let app = Router::new()
        .route("/readyz", get(readiness))
        .with_state(AppState {
            db: db.clone(),
            jwks: JwksCache::new("http://127.0.0.1:1".into()),
            ratelimit_cache: Default::default(),
            background_queue: BackgroundQueue::new(mpsc::channel(1).0),
            jobs,
            r2: None,
            resend: resend_rs::Resend::new("re_test"),
            resend_from_email: "test@example.test".into(),
            stripe: None,
            rust_api_secret: "test-rust-api-secret-at-least-32-chars".into(),
        });
    let request = || Request::get("/readyz").body(Body::empty()).unwrap();

    assert_eq!(
        app.clone().oneshot(request()).await.unwrap().status(),
        StatusCode::OK
    );

    db.close().await;
    assert_eq!(
        app.oneshot(request()).await.unwrap().status(),
        StatusCode::SERVICE_UNAVAILABLE
    );
}
