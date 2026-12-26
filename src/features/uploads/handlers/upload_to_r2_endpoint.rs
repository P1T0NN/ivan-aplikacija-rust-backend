use aws_sdk_s3::primitives::ByteStream;
use axum::{
    Json,
    extract::{Multipart, State, multipart::MultipartRejection},
    http::StatusCode,
};
use serde::Serialize;
use tokio::{sync::Semaphore, task::spawn_blocking};
use uuid::Uuid;

use crate::{
    errors::{AppError, AppResult},
    features::uploads::{
        uploads_config::UPLOADS_CONFIG, uploads_errors::UploadError,
        utils::optimize_image::optimize_image,
    },
    state::AppState,
};

static OPTIMIZER_SLOTS: Semaphore = Semaphore::const_new(UPLOADS_CONFIG.max_concurrent_optimizations);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UploadResponse {
    pub object_key: String,
}

pub async fn upload_to_r2_endpoint(
    State(state): State<AppState>,
    multipart: Result<Multipart, MultipartRejection>,
) -> AppResult<(StatusCode, Json<UploadResponse>)> {
    let Some(storage) = state.r2 else {
        return Err(UploadError::StorageUnavailable.into());
    };
    
    let mut multipart = multipart.map_err(|_| UploadError::InvalidForm)?;

    let field = match multipart
        .next_field()
        .await
        .map_err(UploadError::Multipart)?
    {
        Some(field) if field.name() == Some("image") => field,
        _ => return Err(UploadError::InvalidForm.into()),
    };
    
    let image = field.bytes().await.map_err(UploadError::Multipart)?;
    if image.len() > UPLOADS_CONFIG.max_input_bytes {
        return Err(UploadError::TooLarge.into());
    }
    
    let has_extra_field = multipart
        .next_field()
        .await
        .map_err(UploadError::Multipart)?
        .is_some();
    
    if has_extra_field {
        return Err(UploadError::InvalidForm.into());
    }

    let permit = OPTIMIZER_SLOTS
        .try_acquire()
        .map_err(|_| UploadError::OptimizerBusy)?;
    
    let optimized = spawn_blocking(move || {
        let _permit = permit;
        optimize_image(&image)
    })
    .await
    .map_err(AppError::internal)??;

    let object_key = format!("{}.webp", Uuid::now_v7());
    storage
        .client
        .put_object()
        .bucket(storage.bucket_name)
        .key(&object_key)
        .content_type("image/webp")
        .body(ByteStream::from(optimized))
        .send()
        .await
        .map_err(AppError::internal)?;

    Ok((StatusCode::CREATED, Json(UploadResponse { object_key })))
}
