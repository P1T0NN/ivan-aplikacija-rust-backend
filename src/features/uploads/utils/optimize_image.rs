use std::io::Cursor;

use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits, imageops::FilterType};

use crate::features::uploads::{uploads_config::UPLOADS_CONFIG, uploads_errors::UploadError};

/// Converts a JPEG or PNG upload to lossy WebP while preserving its aspect ratio.
pub fn optimize_image(bytes: &[u8]) -> Result<Vec<u8>, UploadError> {
    if bytes.len() > UPLOADS_CONFIG.max_input_bytes {
        return Err(UploadError::TooLarge);
    }

    let format = match image::guess_format(bytes) {
        Ok(format @ (ImageFormat::Jpeg | ImageFormat::Png)) => format,
        _ => return Err(UploadError::UnsupportedFormat),
    };

    let mut limits = Limits::default();
    limits.max_image_width = Some(UPLOADS_CONFIG.max_input_dimension);
    limits.max_image_height = Some(UPLOADS_CONFIG.max_input_dimension);
    limits.max_alloc = Some(UPLOADS_CONFIG.max_decode_alloc_bytes);

    let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
    reader.limits(limits.clone());
    let mut decoder = reader.into_decoder()?;
    // Account for the output pixel buffer before decoding with orientation metadata.
    limits.reserve(decoder.total_bytes())?;
    decoder.set_limits(limits)?;
    let orientation = decoder.orientation()?;
    let mut image = DynamicImage::from_decoder(decoder)?;
    image.apply_orientation(orientation);

    let max_output_dimension = UPLOADS_CONFIG.max_output_dimension;
    if image.width() > max_output_dimension || image.height() > max_output_dimension {
        image = image.resize(
            max_output_dimension,
            max_output_dimension,
            FilterType::Lanczos3,
        );
    }

    let pixels = image.into_rgba8();
    let encoder = webp::Encoder::from_rgba(&pixels, pixels.width(), pixels.height());
    match encoder.encode_simple(false, UPLOADS_CONFIG.webp_quality) {
        Ok(webp) => Ok(webp.to_vec()),
        Err(error) => Err(UploadError::Encode(error)),
    }
}
