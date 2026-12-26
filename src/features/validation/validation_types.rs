/// Extracts JSON and rejects requests that fail the request type's Garde rules.
pub struct ValidatedJson<T>(pub T);

/// Extracts the URL path parameters (like `Path<T>`), but a malformed value (for example an id that is not a UUID)
/// becomes our JSON `AppError::BadRequest` instead of axum's plain-text rejection.
pub struct AppPath<T>(pub T);

/// Extracts the query string (like `Query<T>`), but a malformed value (for example `?page=abc`)
/// becomes our JSON `AppError::BadRequest` instead of axum's plain-text rejection.
pub struct AppQuery<T>(pub T);

/// Extracts the query string like `AppQuery`, then rejects it if it fails the query type's Garde rules
/// (for example a `?search=` longer than allowed), with the same per-field validation JSON as `ValidatedJson`.
pub struct ValidatedQuery<T>(pub T);
