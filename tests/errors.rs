use axum::{
    body::{Body, to_bytes},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use rust_starting_template::errors::{AppError, FieldError};
use serde_json::json;

async fn body(e: AppError) -> (StatusCode, serde_json::Value, Response) {
    let (parts, b) = e.into_response().into_parts();
    let bytes = to_bytes(b, usize::MAX).await.unwrap();
    let status = parts.status;
    (status, serde_json::from_slice(&bytes).unwrap(), Response::from_parts(parts, Body::empty()))
}

#[tokio::test]
async fn internal_does_not_leak_details() {
    let (status, json, _) = body(AppError::internal("db password is hunter2")).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(json, json!({ "error": { "code": "internal", "message": "internal error" } }));
}

#[tokio::test]
async fn validation_lists_fields() {
    let e = AppError::Validation(vec![FieldError::new("email", "invalid email")]);
    let (status, json, _) = body(e).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(json["error"]["fields"], json!([{ "field": "email", "message": "invalid email" }]));
}

#[tokio::test]
async fn rate_limited_sets_retry_after() {
    let (status, _, res) = body(AppError::RateLimited { retry_after_secs: 30 }).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(res.headers()[header::RETRY_AFTER], "30");
}
