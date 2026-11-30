use image::{
    ExtendedColorType, ImageEncoder,
    codecs::{jpeg::JpegEncoder, png::PngEncoder},
};
use rust_starting_template::features::uploads::{
    uploads_errors::UploadError, utils::optimize_image::optimize_image,
};

#[test]
fn resizes_a_transparent_png_and_returns_webp() {
    let input = transparent_png(2000, 1000);
    let output = optimize_image(&input).unwrap();
    let decoded = webp::Decoder::new(&output).decode().unwrap();

    assert_eq!((decoded.width(), decoded.height()), (1600, 800));
    assert!(decoded.is_alpha());
    assert_eq!(decoded[3], 128);
}

#[test]
fn rotates_jpeg_from_exif_without_upscaling() {
    let mut input = Vec::new();
    let mut jpeg = JpegEncoder::new(&mut input);
    // Little-endian TIFF directory containing one EXIF orientation entry (rotate 90 degrees).
    jpeg.set_exif_metadata(
        b"II\x2a\x00\x08\x00\x00\x00\x01\x00\x12\x01\x03\x00\x01\x00\x00\x00\x06\x00\x00\x00\x00\x00\x00\x00"
            .to_vec(),
    )
    .unwrap();
    jpeg.write_image(&[128; 32 * 16 * 3], 32, 16, ExtendedColorType::Rgb8)
        .unwrap();

    let output = optimize_image(&input).unwrap();
    let decoded = webp::Decoder::new(&output).decode().unwrap();
    assert_eq!((decoded.width(), decoded.height()), (16, 32));
}

#[test]
fn rejects_invalid_input_and_limits_image_size() {
    assert!(matches!(
        optimize_image(b"GIF89a"),
        Err(UploadError::UnsupportedFormat)
    ));
    assert!(matches!(
        optimize_image(b"\x89PNG\r\n\x1a\n"),
        Err(UploadError::Decode(_))
    ));
    assert!(matches!(
        optimize_image(&vec![0; 10 * 1024 * 1024 + 1]),
        Err(UploadError::TooLarge)
    ));
    assert!(matches!(
        optimize_image(&transparent_png(4097, 1)),
        Err(UploadError::TooLarge)
    ));
}

fn transparent_png(width: u32, height: u32) -> Vec<u8> {
    let pixels = image::RgbaImage::from_pixel(width, height, image::Rgba([20, 40, 60, 128]));
    let mut bytes = Vec::new();
    PngEncoder::new(&mut bytes)
        .write_image(&pixels, width, height, ExtendedColorType::Rgba8)
        .unwrap();
    bytes
}
