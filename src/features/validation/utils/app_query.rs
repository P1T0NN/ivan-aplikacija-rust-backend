use axum::{
    extract::{FromRequestParts, Query},
    http::request::Parts,
};
use serde::de::DeserializeOwned;

use crate::{errors::AppError, features::validation::validation_types::AppQuery};

// FromRequestParts (not FromRequest): the query string is in the request's head, not its body,
// so AppQuery can be used next to a body extractor like ValidatedJson, in any position before it.
// The message is fixed on purpose: axum's own rejection text names Rust types, which the client should not see.
impl<S, T> FromRequestParts<S> for AppQuery<T>
where
    S: Send + Sync,
    T: DeserializeOwned,
{
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        match Query::<T>::from_request_parts(parts, state).await {
            Ok(Query(value)) => Ok(Self(value)),
            Err(_) => Err(AppError::BadRequest("invalid query string".into())),
        }
    }
}
