use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode},
    routing::get,
};
use rust_starting_template::{
    features::{
        background_queue::background_queue_types::BackgroundQueue, health::readiness::readiness,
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
    let app = Router::new()
        .route("/readyz", get(readiness))
        .with_state(AppState {
            db: db.clone(),
            better_auth_secret: "test-secret".into(),
            ratelimit_cache: Default::default(),
            background_queue: BackgroundQueue::new(mpsc::channel(1).0),
            r2: None,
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
