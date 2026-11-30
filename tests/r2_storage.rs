use std::time::Duration;

use aws_sdk_s3::presigning::PresigningConfig;
use rust_starting_template::{env_config::R2Config, features::uploads::r2_storage::R2Storage};

#[tokio::test]
async fn r2_client_signs_requests_for_the_configured_bucket_and_endpoint() {
    let storage = R2Storage::new(R2Config {
        endpoint_url: "https://example.r2.cloudflarestorage.com".into(),
        bucket_name: "test-bucket".into(),
        access_key_id: "test-access-key".into(),
        secret_access_key: "test-secret-key".into(),
    });
    let expiry = Duration::from_secs(60); // 60 seconds of validity for the signed URL.
    let request = storage
        .client
        .put_object()
        .bucket(&storage.bucket_name)
        .key("test.webp")
        .presigned(PresigningConfig::expires_in(expiry).unwrap())
        .await
        .unwrap();

    let url = request.uri();
    assert!(url.starts_with("https://example.r2.cloudflarestorage.com/test-bucket/test.webp?"));
    assert!(url.contains("X-Amz-Credential=test-access-key%2F"));
    assert!(url.contains("%2Fauto%2Fs3%2Faws4_request"));
}
