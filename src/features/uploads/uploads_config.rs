pub struct UploadsConfig {
    pub max_input_bytes: usize,
    pub max_multipart_overhead_bytes: usize,
    pub max_concurrent_optimizations: usize,
    pub max_input_dimension: u32,
    pub max_output_dimension: u32,
    pub max_decode_alloc_bytes: u64,
    pub webp_quality: f32,
}

pub const UPLOADS_CONFIG: UploadsConfig = UploadsConfig {
    max_input_bytes: 10 * 1024 * 1024,       // 10 MiB of uploaded data.
    max_multipart_overhead_bytes: 64 * 1024, // 64 KiB for multipart headers and boundaries.
    max_concurrent_optimizations: 2,         // 2 images decoded and encoded at a time per process.
    max_input_dimension: 4096,               // 4,096 pixels per input side.
    max_output_dimension: 1600,              // 1,600 pixels per output side.
    max_decode_alloc_bytes: 128 * 1024 * 1024, // 128 MiB decoder allocation limit.
    webp_quality: 80.0,                      // 80 on WebP's 0–100 quality scale.
};
