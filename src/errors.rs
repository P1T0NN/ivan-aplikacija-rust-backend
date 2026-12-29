//! App-wide error type. Every handler returns `AppResult<T>`.
//!
//! How to use in a feature (`src/features/<name>/<feature>_errors.rs`):
//!
//! ```ignore
//! #[derive(Debug, thiserror::Error)]
//! pub enum AffiliateError {
//!     #[error("affiliate not found")]
//!     NotFound,
//!     #[error("referral code already taken")]
//!     CodeTaken,
//!     #[error(transparent)]
//!     Db(#[from] sqlx::Error),
//! }
//!
//! impl From<AffiliateError> for AppError {
//!     fn from(e: AffiliateError) -> Self {
//!         // No `_ =>` arm: adding a variant breaks the build until it is mapped here.
//!         match e {
//!             AffiliateError::NotFound => AppError::NotFound("affiliate"),
//!             AffiliateError::CodeTaken => AppError::Conflict("referral code already taken".into()),
//!             AffiliateError::Db(e) => AppError::internal(e),
//!         }
//!     }
//! }
//! ```
//!
//! Then in handlers just use `?`. Unknown errors never convert silently:
//! there is no blanket `From<E>`, so you must say `.map_err(AppError::internal)`.

use axum::{
    Json,
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde_json::json;

use crate::features::posthog::utils::posthog_report_exception::posthog_report_exception;

pub type AppResult<T> = Result<T, AppError>;

type BoxError = Box<dyn std::error::Error + Send + Sync + 'static>;

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    /// Malformed request the client can fix (bad JSON, bad query param).
    #[error("{0}")]
    BadRequest(String),

    #[error("{0}")]
    PayloadTooLarge(String),

    /// Well-formed input that failed validation, per field (for forms).
    #[error("validation failed")]
    Validation(Vec<FieldError>),

    /// Not logged in / bad or expired credentials.
    #[error("unauthorized")]
    Unauthorized,

    /// Logged in, but not allowed.
    #[error("forbidden")]
    Forbidden,

    /// The resource name, e.g. `NotFound("affiliate")`.
    #[error("{0} not found")]
    NotFound(&'static str),

    /// State conflict: duplicate, already done, version mismatch.
    #[error("{0}")]
    Conflict(String),

    /// The organization isn't paid for, so nobody can open it. Has its own status and code (423, "organization_locked"), so
    /// the frontend can tell it apart from "forbidden" and "not found". Never says why: members must not learn it is about money.
    #[error("this organization is temporarily unavailable")]
    OrganizationLocked,

    #[error("too many requests")]
    RateLimited { retry_after_secs: u64 },

    #[error("{0}")]
    ServiceUnavailable(&'static str),

    /// Our fault. Logged with full detail, client only sees a generic message.
    #[error("internal error")]
    Internal(#[source] BoxError),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldError {
    pub field: String,
    pub message: String,
}

impl FieldError {
    pub fn new(field: impl Into<String>, message: impl Into<String>) -> Self {
        Self { field: field.into(), message: message.into() }
    }
}

impl AppError {
    /// Wrap any unexpected error: `.map_err(AppError::internal)?`
    pub fn internal(e: impl Into<BoxError>) -> Self {
        Self::Internal(e.into())
    }

    pub fn status(&self) -> StatusCode {
        match self {
            Self::BadRequest(_) => StatusCode::BAD_REQUEST,
            Self::PayloadTooLarge(_) => StatusCode::PAYLOAD_TOO_LARGE,
            Self::Validation(_) => StatusCode::UNPROCESSABLE_ENTITY,
            Self::Unauthorized => StatusCode::UNAUTHORIZED,
            Self::Forbidden => StatusCode::FORBIDDEN,
            Self::NotFound(_) => StatusCode::NOT_FOUND,
            Self::Conflict(_) => StatusCode::CONFLICT,
            Self::OrganizationLocked => StatusCode::LOCKED,
            Self::RateLimited { .. } => StatusCode::TOO_MANY_REQUESTS,
            Self::ServiceUnavailable(_) => StatusCode::SERVICE_UNAVAILABLE,
            Self::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    /// Stable machine-readable code. The frontend switches on this, never on `message`.
    pub fn code(&self) -> &'static str {
        match self {
            Self::BadRequest(_) => "bad_request",
            Self::PayloadTooLarge(_) => "payload_too_large",
            Self::Validation(_) => "validation",
            Self::Unauthorized => "unauthorized",
            Self::Forbidden => "forbidden",
            Self::NotFound(_) => "not_found",
            Self::Conflict(_) => "conflict",
            Self::OrganizationLocked => "organization_locked",
            Self::RateLimited { .. } => "rate_limited",
            Self::ServiceUnavailable(_) => "service_unavailable",
            Self::Internal(_) => "internal",
        }
    }
}

/// Response body, always the same shape:
/// `{ "error": { "code": "...", "message": "...", "fields": [ { "field", "message" } ] } }`
/// (`fields` only present for `validation`).
impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        if let Self::Internal(e) = &self {
            // shortcut: eprintln, swap for tracing::error! once tracing is added.
            eprintln!("internal error: {e:?}");
            let sqlstate = e
                .downcast_ref::<sqlx::Error>()
                .and_then(sqlx::Error::as_database_error)
                .and_then(sqlx::error::DatabaseError::code);
            posthog_report_exception(
                "Internal HTTP error",
                sqlstate.map(|code| ("sqlstate", json!(code))),
            );
        }

        let mut error = json!({ "code": self.code(), "message": self.to_string() });
        if let Self::Validation(fields) = &self {
            error["fields"] = fields
                .iter()
                .map(|f| json!({ "field": f.field, "message": f.message }))
                .collect();
        }

        let mut res = (self.status(), Json(json!({ "error": error }))).into_response();
        if let Self::RateLimited { retry_after_secs } = self {
            res.headers_mut().insert(header::RETRY_AFTER, HeaderValue::from(retry_after_secs));
        }
        res
    }
}

