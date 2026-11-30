use axum::{
    Router, body::Body, extract::Request, http::StatusCode, middleware::from_fn_with_state,
    routing::get,
};
use rust_starting_template::{
    features::{
        auth::auth_middleware::require_authenticated,
        background_queue::background_queue_types::BackgroundQueue,
    },
    state::AppState,
};
use tower::ServiceExt;

#[tokio::test]
async fn authentication_rejects_requests_without_a_session() {
    let state = AppState {
        db: sqlx::PgPool::connect_lazy("postgres://localhost:1/none").unwrap(),
        better_auth_secret: "test-secret".into(),
        ratelimit_cache: Default::default(),
        background_queue: BackgroundQueue::new(tokio::sync::mpsc::channel(1).0),
        r2: None,
    };
    let app = Router::new()
        .route("/", get(|| async { StatusCode::NO_CONTENT }))
        .route_layer(from_fn_with_state(state, require_authenticated));

    let response = app.oneshot(Request::new(Body::empty())).await.unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}
