use sqlx::PgPool;

pub async fn delete_successful_jobs(db: &PgPool) -> Result<(), sqlx::Error> {
    // Deletes successful jobs finished at least a day ago and returns execution status.
    sqlx::query!(
        r#"
        DELETE FROM "job"
        WHERE "status" = 'success'
          AND "finishedAt" <= CURRENT_TIMESTAMP - INTERVAL '24 hours'
        "#
    )
    .execute(db)
    .await?;
    
    Ok(())
}
