use axum::{
    Json,
    extract::{FromRequest, Request},
    response::{IntoResponse, Response},
};
use garde::Validate;
use serde::de::DeserializeOwned;

use crate::{errors::AppError, features::validation::validation_types::ValidatedJson};

impl<S, T> FromRequest<S> for ValidatedJson<T>
where
    S: Send + Sync,
    T: DeserializeOwned + Validate<Context = ()>,
{
    type Rejection = Response;

    async fn from_request(request: Request, state: &S) -> Result<Self, Self::Rejection> {
        let Json(value) = match Json::<T>::from_request(request, state).await {
            Ok(json) => json,
            Err(error) => return Err(error.into_response()),
        };

        if let Err(report) = value.validate() {
            return Err(AppError::from(report).into_response());
        }

        Ok(Self(value))
    }
}
