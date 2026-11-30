use sqlx::PgPool;

/// Connects to the database and runs pending migrations from `src/database/migrations/`.
pub async fn connect(database_url: &str) -> Result<PgPool, Box<dyn std::error::Error + Send + Sync>> {
    let db = PgPool::connect(database_url).await?;
    sqlx::migrate!("src/database/migrations").run(&db).await?;
    Ok(db)
}
