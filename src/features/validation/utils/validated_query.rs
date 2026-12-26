use axum::{
    extract::{FromRequestParts, Query},
    http::request::Parts,
};
use garde::Validate;
use serde::de::DeserializeOwned;

use crate::{errors::AppError, features::validation::validation_types::ValidatedQuery};

// Like AppQuery (a malformed query string becomes our fixed BadRequest message, not axum's text that names Rust types),
// plus the Garde check that ValidatedJson does for bodies: a value that breaks a #[garde(...)] rule
// becomes AppError::Validation with the field's camelCase name.
impl<S, T> FromRequestParts<S> for ValidatedQuery<T>
where
    S: Send + Sync,
    T: DeserializeOwned + Validate<Context = ()>,
{
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let value = match Query::<T>::from_request_parts(parts, state).await {
            Ok(Query(value)) => value,
            Err(_) => return Err(AppError::BadRequest("invalid query string".into())),
        };

        if let Err(report) = value.validate() {
            return Err(AppError::from(report));
        }

        Ok(Self(value))
    }
}
