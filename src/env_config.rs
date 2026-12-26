/// Application settings read once at startup.
pub struct EnvConfig {
    pub database_url: String,
    pub port: u16,
    /// The Better Auth server's base URL, the frontend's EXPO_PUBLIC_BETTER_AUTH_URL, without a trailing slash.
    /// Rust fetches the JWT public keys from {better_auth_url}/api/auth/jwks, and every JWT's "iss" and "aud" must equal it.
    pub better_auth_url: String,
    pub public_posthog_host: String,
    pub public_posthog_project_api_key: String,
    pub resend_api_key: String,
    /// Sender of every email, e.g. `Ivan Aplikacija <noreply@yourdomain.com>`. Must be on a domain verified in Resend.
    pub resend_from_email: String,
    /// Shared with the Better Auth server. It sends it as `Authorization: Bearer <secret>` to call internal endpoints.
    pub rust_api_secret: String,
    pub r2: Option<R2Config>,
}

pub struct R2Config {
    pub endpoint_url: String,
    pub bucket_name: String,
    pub access_key_id: String,
    pub secret_access_key: String,
}

fn required(name: &'static str, errors: &mut Vec<String>) -> String {
    std::env::var(name).unwrap_or_else(|_| {
        errors.push(format!("{name} is not set in .env file"));
        String::new()
    })
}

fn optional_r2(errors: &mut Vec<String>) -> Option<R2Config> {
    let settings = [
        "R2_ENDPOINT_URL",
        "R2_BUCKET_NAME",
        "R2_ACCESS_KEY_ID",
        "R2_SECRET_ACCESS_KEY",
    ]
    .map(|name| (name, std::env::var(name)));

    if settings.iter().all(|(_, value)| match value {
        Ok(value) => value.trim().is_empty(),
        Err(std::env::VarError::NotPresent) => true,
        Err(std::env::VarError::NotUnicode(_)) => false,
    }) {
        return None;
    }

    let [endpoint_url, bucket_name, access_key_id, secret_access_key] =
        settings.map(|(name, value)| match value {
            Ok(value) if !value.trim().is_empty() => value,
            _ => {
                errors.push(format!("{name} must be set to enable R2"));
                String::new()
            }
        });

    Some(R2Config {
        endpoint_url,
        bucket_name,
        access_key_id,
        secret_access_key,
    })
}

impl EnvConfig {
    /// Reads all vars and reports every missing or invalid one at once, not just the first.
    pub fn from_env() -> Result<Self, String> {
        let mut errors = Vec::new();

        let database_url = required("DATABASE_URL", &mut errors);
        // Trailing slashes are removed: a JWT's "iss" and "aud" must match it exactly.
        let better_auth_url = required("BETTER_AUTH_URL", &mut errors).trim_end_matches('/').to_string();
        let port = std::env::var("PORT")
            .unwrap_or_else(|_| "3000".into())
            .parse()
            .unwrap_or_else(|_| {
                errors.push("PORT must be a number".into());
                0
            });
        let public_posthog_host = required("PUBLIC_POSTHOG_HOST", &mut errors);
        let public_posthog_project_api_key =
            required("PUBLIC_POSTHOG_PROJECT_API_KEY", &mut errors);
        let resend_api_key = required("RESEND_API_KEY", &mut errors);
        let resend_from_email = required("RESEND_FROM_EMAIL", &mut errors);
        let rust_api_secret = required("RUST_API_SECRET", &mut errors);
        // A short secret can be guessed. 32 characters is the minimum, like Better Auth's secret.
        if !rust_api_secret.is_empty() && rust_api_secret.len() < 32 {
            errors.push("RUST_API_SECRET must be at least 32 characters".into());
        }
        let r2 = optional_r2(&mut errors);

        if !errors.is_empty() {
            return Err(errors.join(", "));
        }

        Ok(Self {
            database_url,
            port,
            better_auth_url,
            public_posthog_host,
            public_posthog_project_api_key,
            resend_api_key,
            resend_from_email,
            rust_api_secret,
            r2,
        })
    }
}
