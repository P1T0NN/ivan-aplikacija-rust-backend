use aws_sdk_s3::{
    Client, Config,
    config::{Credentials, Region, RequestChecksumCalculation},
};

use crate::env_config::R2Config;

#[derive(Clone)]
pub struct R2Storage {
    pub client: Client,
    pub bucket_name: String,
}

impl R2Storage {
    pub fn new(config: R2Config) -> Self {
        let credentials = Credentials::new(
            config.access_key_id,
            config.secret_access_key,
            None,
            None,
            "R2",
        );
        let client_config = Config::builder()
            .behavior_version_latest()
            .region(Region::new("auto"))
            .endpoint_url(config.endpoint_url)
            .force_path_style(true)
            // The SDK defaults to a full-object CRC32 checksum, which R2 does not support.
            .request_checksum_calculation(RequestChecksumCalculation::WhenRequired)
            .credentials_provider(credentials)
            .build();

        Self {
            client: Client::from_conf(client_config),
            bucket_name: config.bucket_name,
        }
    }
}
