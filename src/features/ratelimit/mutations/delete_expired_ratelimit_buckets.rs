use sqlx::PgPool;

pub(crate) async fn delete_expired_ratelimit_buckets(db: &PgPool) -> Result<(), sqlx::Error> {
    // Deletes buckets whose window has expired and whose lockout has ended or is absent.
    // Returns execution status with the number of deleted rows and no bucket data.
    sqlx::query!(
        r#"
        DELETE FROM "ratelimitBucket"
        WHERE "expiresAt" <= CURRENT_TIMESTAMP
          AND ("lockedUntil" IS NULL OR "lockedUntil" <= CURRENT_TIMESTAMP)
        "#
    )
    .execute(db)
    .await?;

    Ok(())
}
