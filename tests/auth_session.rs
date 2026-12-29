mod support;

use axum::{
    Extension, Router,
    body::Body,
    extract::Request,
    http::{HeaderMap, HeaderValue, StatusCode, header::AUTHORIZATION},
    middleware::{from_fn, from_fn_with_state},
    routing::get,
};
use rust_starting_template::{
    features::auth::{
        auth_errors::AuthError,
        auth_middleware::{require_admin, require_authenticated},
        auth_types::AuthenticatedUser,
        helpers::{get_session_user::get_session_user, get_session_user_id::get_session_user_id},
    },
    features::{background_queue::background_queue_types::BackgroundQueue, jobs::jobs_types::JobQueue},
    state::AppState,
};
use support::jwt::{TEST_KID, claims_for, now, sign, sign_with_kid, test_jwks_cache, token_for};
use tower::ServiceExt;

// The pool points at a closed port: nothing in the JWT check touches the database.
fn state() -> AppState {
    let db = sqlx::PgPool::connect_lazy("postgres://localhost:1/none").unwrap();
    let jobs = JobQueue::new(db.clone());
    AppState {
        db,
        jwks: test_jwks_cache(),
        ratelimit_cache: Default::default(),
        background_queue: BackgroundQueue::new(tokio::sync::mpsc::channel(1).0),
        jobs,
        r2: None,
        resend: resend_rs::Resend::new("re_test"),
        resend_from_email: "test@example.test".into(),
        stripe: None,
        rust_api_secret: "test-rust-api-secret-at-least-32-chars".into(),
    }
}

fn bearer(token: &str) -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert(AUTHORIZATION, HeaderValue::from_str(&format!("Bearer {token}")).unwrap());
    headers
}

#[tokio::test]
async fn no_token_is_anonymous() {
    assert!(matches!(get_session_user_id(&HeaderMap::new(), &state()).await, Ok(None)));
}

#[tokio::test]
async fn malformed_token_is_anonymous() {
    let headers = bearer("not-a-jwt");
    assert!(matches!(get_session_user_id(&headers, &state()).await, Ok(None)));
}

#[tokio::test]
async fn valid_token_gives_the_user_and_role() {
    let headers = bearer(&token_for("user-1", Some("admin")));
    let user = get_session_user(&headers, &state()).await.unwrap().unwrap();
    assert_eq!(user.user_id.0, "user-1");
    assert_eq!(user.role.as_deref(), Some("admin"));
}

#[tokio::test]
async fn null_role_becomes_none() {
    let headers = bearer(&token_for("user-1", None));
    let user = get_session_user(&headers, &state()).await.unwrap().unwrap();
    assert_eq!(user.role, None);
}

#[tokio::test]
async fn expired_token_is_anonymous() {
    let mut claims = claims_for("user-1", None);
    // Past jsonwebtoken's 60 seconds of leeway.
    claims["exp"] = (now() - 120).into();
    assert!(matches!(get_session_user_id(&bearer(&sign(&claims)), &state()).await, Ok(None)));
}

#[tokio::test]
async fn wrong_issuer_is_anonymous() {
    let mut claims = claims_for("user-1", None);
    claims["iss"] = "http://someone-else.test".into();
    assert!(matches!(get_session_user_id(&bearer(&sign(&claims)), &state()).await, Ok(None)));
}

#[tokio::test]
async fn wrong_audience_is_anonymous() {
    let mut claims = claims_for("user-1", None);
    claims["aud"] = "http://someone-else.test".into();
    assert!(matches!(get_session_user_id(&bearer(&sign(&claims)), &state()).await, Ok(None)));
}

#[tokio::test]
async fn tampered_token_is_anonymous() {
    // Swaps in another payload (a different user) but keeps the original signature.
    let token = token_for("user-1", None);
    let other = token_for("admin-user", Some("admin"));
    let parts: Vec<&str> = token.split('.').collect();
    let other_parts: Vec<&str> = other.split('.').collect();
    let tampered = format!("{}.{}.{}", parts[0], other_parts[1], parts[2]);
    assert!(matches!(get_session_user_id(&bearer(&tampered), &state()).await, Ok(None)));
}

#[tokio::test]
async fn unknown_key_id_fetches_the_keys_again() {
    // Fetching is allowed: the cooldown is cleared. The fetch goes to a closed port, so it fails.
    let state = state();
    state.jwks.state.write().unwrap().last_fetch_attempt = None;
    let headers = bearer(&sign_with_kid(&claims_for("user-1", None), "rotated-key"));
    assert!(matches!(get_session_user_id(&headers, &state).await, Err(AuthError::JwksFetch(_))));
}

#[tokio::test]
async fn unknown_key_id_within_the_cooldown_is_anonymous() {
    // The cache was just filled, so no new fetch is tried: the token simply can't be verified.
    let headers = bearer(&sign_with_kid(&claims_for("user-1", None), "rotated-key"));
    assert!(matches!(get_session_user_id(&headers, &state()).await, Ok(None)));
    // The known key still works.
    let headers = bearer(&sign_with_kid(&claims_for("user-1", None), TEST_KID));
    assert!(matches!(get_session_user_id(&headers, &state()).await, Ok(Some(_))));
}

#[tokio::test]
async fn admin_middleware_uses_the_role_from_the_token() {
    let app = Router::new()
        .route(
            "/",
            get(|Extension(_caller): Extension<AuthenticatedUser>| async {
                StatusCode::NO_CONTENT
            }),
        )
        .route_layer(from_fn(require_admin))
        .route_layer(from_fn_with_state(state(), require_authenticated));

    let request = |authorization: Option<String>| {
        let mut builder = Request::builder();
        if let Some(authorization) = authorization {
            builder = builder.header(AUTHORIZATION, authorization);
        }
        builder.body(Body::empty()).unwrap()
    };

    for (role, status) in [
        (Some("user"), StatusCode::FORBIDDEN),
        (Some("admin"), StatusCode::NO_CONTENT),
        (Some("user,admin"), StatusCode::NO_CONTENT),
        (Some("superadmin"), StatusCode::FORBIDDEN),
        (None, StatusCode::FORBIDDEN),
    ] {
        let token = token_for("some-user", role);
        let response = app.clone().oneshot(request(Some(format!("Bearer {token}")))).await.unwrap();
        assert_eq!(response.status(), status, "{role:?}");
    }

    let response = app.clone().oneshot(request(None)).await.unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);

    let response = app.oneshot(request(Some("Bearer not-a-jwt".into()))).await.unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}
