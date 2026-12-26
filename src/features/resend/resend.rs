use resend_rs::Resend;

pub fn resend_init(api_key: &str) -> Resend {
    // Builds the Resend client from the API key. No network call happens here, and it cannot fail.
    // The client is cheap to clone: every clone shares the same HTTP connection pool.
    Resend::new(api_key)
}
