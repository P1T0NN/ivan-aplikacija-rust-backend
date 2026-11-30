pub async fn initialize_posthog(
    project_api_key: String,
    host: String,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let posthog_options = match posthog::ClientOptionsBuilder::default()
        .api_key(project_api_key)
        .host(host)
        .build()
    {
        Ok(options) => options,
        Err(error) => return Err(error.into()),
    };

    if let Err(error) = posthog::init_global(posthog_options).await {
        return Err(error.into());
    }

    Ok(())
}
