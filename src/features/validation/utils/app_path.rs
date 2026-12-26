use axum::{
    extract::{FromRequestParts, Path},
    http::request::Parts,
};
use serde::de::DeserializeOwned;

use crate::{errors::AppError, features::validation::validation_types::AppPath};

// FromRequestParts (not FromRequest): the path is in the request's head, not its body,
// so AppPath can be used next to a body extractor like ValidatedJson, in any position before it.
// The message is fixed on purpose: axum's own rejection text names Rust types, which the client should not see.
impl<S, T> FromRequestParts<S> for AppPath<T>
where
    S: Send + Sync,
    T: DeserializeOwned + Send,
{
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        match Path::<T>::from_request_parts(parts, state).await {
            Ok(Path(value)) => Ok(Self(value)),
            Err(_) => Err(AppError::BadRequest("invalid path parameter".into())),
        }
    }
}
