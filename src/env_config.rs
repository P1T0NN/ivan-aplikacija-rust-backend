/// Application settings read once at startup.
pub struct EnvConfig {
    pub database_url: String,
    pub port: u16,
    /// Same value as the frontend's Better Auth secret. Used to check session cookie signatures.
    pub better_auth_secret: String,
    pub public_posthog_host: String,
    pub public_posthog_project_api_key: String,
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
        let better_auth_secret = required("BETTER_AUTH_SECRET", &mut errors);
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
        let r2 = optional_r2(&mut errors);

        if !errors.is_empty() {
            return Err(errors.join(", "));
        }

        Ok(Self {
            database_url,
            port,
            better_auth_secret,
            public_posthog_host,
            public_posthog_project_api_key,
            r2,
        })
    }
}
