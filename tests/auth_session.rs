use axum::{
    Extension, Router,
    body::Body,
    extract::Request,
    http::{HeaderMap, HeaderValue, StatusCode, header::COOKIE},
    middleware::{from_fn, from_fn_with_state},
    routing::get,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use hmac::{Hmac, KeyInit, Mac};
use rust_starting_template::{
    features::auth::{
        auth_errors::AuthError,
        auth_middleware::{require_admin, require_authenticated},
        auth_types::AuthenticatedUser,
        helpers::get_session_user_id::get_session_user_id,
    },
    features::background_queue::background_queue_types::BackgroundQueue,
    state::AppState,
};
use sha2::Sha256;
use tower::ServiceExt;

const SECRET: &str = "test-secret-at-least-32-characters-long";

// The pool points at a closed port: any test that reaches the database query gets `AuthError::Db`.
// That lets us prove which cookies are rejected BEFORE the database, without needing a real one.
fn state() -> AppState {
    AppState {
        db: sqlx::PgPool::connect_lazy("postgres://localhost:1/none").unwrap(),
        better_auth_secret: SECRET.to_string(),
        ratelimit_cache: Default::default(),
        background_queue: BackgroundQueue::new(tokio::sync::mpsc::channel(1).0),
        r2: None,
    }
}

// Builds a cookie exactly like Better Auth: encodeURIComponent(token + "." + base64(HMAC-SHA256(secret, token))).
fn signed_cookie(token: &str, secret: &str) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).unwrap();
    mac.update(token.as_bytes());
    let signature = STANDARD.encode(mac.finalize().into_bytes());
    let value = format!("{token}.{signature}").replace('+', "%2B").replace('/', "%2F").replace('=', "%3D");
    format!("theme=dark; better-auth.session_token={value}")
}

fn headers(cookie: &str) -> HeaderMap {
    let mut h = HeaderMap::new();
    h.insert(COOKIE, HeaderValue::from_str(cookie).unwrap());
    h
}

#[tokio::test]
async fn no_cookie_is_anonymous() {
    assert!(matches!(get_session_user_id(&HeaderMap::new(), &state()).await, Ok(None)));
}

#[tokio::test]
async fn cookie_signed_with_wrong_secret_is_anonymous() {
    let h = headers(&signed_cookie("abc123", "some-other-secret"));
    assert!(matches!(get_session_user_id(&h, &state()).await, Ok(None)));
}

#[tokio::test]
async fn malformed_cookie_is_anonymous() {
    let h = headers("better-auth.session_token=no-dot-here");
    assert!(matches!(get_session_user_id(&h, &state()).await, Ok(None)));
}

#[tokio::test]
async fn correctly_signed_cookie_reaches_the_database() {
    // Valid signature → passes every check → runs the query → fails on the closed port.
    let h = headers(&signed_cookie("abc123", SECRET));
    assert!(matches!(get_session_user_id(&h, &state()).await, Err(AuthError::Db(_))));
}

#[tokio::test]
async fn admin_middleware_uses_the_current_role_from_the_session_lookup() {
    dotenvy::dotenv().ok();
    let database_url = std::env::var("DATABASE_URL").unwrap();
    let db = sqlx::postgres::PgPoolOptions::new()
        .max_connections(1)
        .connect(&database_url)
        .await
        .unwrap();

    // Shadows the Better Auth tables on this test connection and inserts users and sessions.
    sqlx::raw_sql(
        r#"
        CREATE TEMP TABLE "user" ("id" text PRIMARY KEY, "role" text);
        CREATE TEMP TABLE "session" (
            "token" text PRIMARY KEY, "user_id" text NOT NULL, "expires_at" timestamp NOT NULL
        );
        INSERT INTO pg_temp."user" ("id", "role") VALUES
            ('regular-user', 'user'),
            ('admin-user', 'admin'),
            ('multi-role-user', 'user,admin'),
            ('similar-role-user', 'superadmin'),
            ('no-role-user', NULL);
        INSERT INTO pg_temp."session" ("token", "user_id", "expires_at")
            SELECT "id", "id", TIMESTAMP 'infinity' FROM pg_temp."user";
        INSERT INTO pg_temp."session" ("token", "user_id", "expires_at") VALUES
            ('expired-session', 'admin-user', TIMESTAMP '-infinity'),
            ('missing-user', 'missing-user', TIMESTAMP 'infinity');
        "#,
    )
    .execute(&db)
    .await
    .unwrap();

    let state = AppState {
        db: db.clone(),
        better_auth_secret: SECRET.into(),
        ratelimit_cache: Default::default(),
        background_queue: BackgroundQueue::new(tokio::sync::mpsc::channel(1).0),
        r2: None,
    };
    let app = Router::new()
        .route(
            "/",
            get(|Extension(_caller): Extension<AuthenticatedUser>| async {
                StatusCode::NO_CONTENT
            }),
        )
        .route_layer(from_fn(require_admin))
        .route_layer(from_fn_with_state(state, require_authenticated));

    let request = |token| {
        let cookie = signed_cookie(token, SECRET)
            .replace("better-auth.session_token=", "__Secure-better-auth.session_token=");
        Request::builder()
            .header(COOKIE, "locale=en")
            .header(COOKIE, cookie)
            .body(Body::empty())
            .unwrap()
    };
    for (token, status) in [
        ("regular-user", StatusCode::FORBIDDEN),
        ("admin-user", StatusCode::NO_CONTENT),
        ("multi-role-user", StatusCode::NO_CONTENT),
        ("similar-role-user", StatusCode::FORBIDDEN),
        ("no-role-user", StatusCode::FORBIDDEN),
        ("expired-session", StatusCode::UNAUTHORIZED),
        ("missing-user", StatusCode::UNAUTHORIZED),
    ] {
        let response = app.clone().oneshot(request(token)).await.unwrap();
        assert_eq!(response.status(), status, "{token}");
    }

    // Demotes the admin fixture while keeping its session active.
    sqlx::raw_sql(r#"UPDATE pg_temp."user" SET "role" = 'user' WHERE "id" = 'admin-user'"#)
        .execute(&db)
        .await
        .unwrap();
    let response = app.oneshot(request("admin-user")).await.unwrap();
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
}
