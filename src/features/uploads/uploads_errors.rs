use axum::{extract::multipart::MultipartError, http::StatusCode};

use crate::errors::AppError;

#[derive(Debug, thiserror::Error)]
pub enum UploadError {
    #[error("expected one multipart field named image")]
    InvalidForm,
    #[error("invalid multipart upload")]
    Multipart(#[source] MultipartError),
    #[error("image storage is unavailable")]
    StorageUnavailable,
    #[error("image optimization is busy, try again")]
    OptimizerBusy,
    #[error("upload a JPEG or PNG image")]
    UnsupportedFormat,
    #[error("image exceeds the allowed file size or dimensions")]
    TooLarge,
    #[error("image could not be decoded")]
    Decode(#[source] image::ImageError),
    #[error("WebP encoding failed: {0:?}")]
    Encode(webp::WebPEncodingError),
}

impl From<image::ImageError> for UploadError {
    fn from(error: image::ImageError) -> Self {
        if matches!(error, image::ImageError::Limits(_)) {
            Self::TooLarge
        } else {
            Self::Decode(error)
        }
    }
}

impl From<UploadError> for AppError {
    fn from(error: UploadError) -> Self {
        match error {
            UploadError::InvalidForm | UploadError::UnsupportedFormat | UploadError::Decode(_) => {
                Self::BadRequest(error.to_string())
            }
            UploadError::TooLarge => Self::PayloadTooLarge(error.to_string()),
            UploadError::Multipart(error) => match error.status() {
                StatusCode::PAYLOAD_TOO_LARGE => {
                    Self::PayloadTooLarge(UploadError::TooLarge.to_string())
                }
                status if status.is_server_error() => Self::internal(error),
                _ => Self::BadRequest(UploadError::InvalidForm.to_string()),
            },
            UploadError::StorageUnavailable => {
                Self::ServiceUnavailable("image storage is unavailable")
            }
            UploadError::OptimizerBusy => {
                Self::ServiceUnavailable("image optimization is busy, try again")
            }
            UploadError::Encode(_) => Self::internal(error),
        }
    }
}
