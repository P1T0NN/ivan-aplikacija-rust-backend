use crate::{features::affiliates::affiliates_errors::AffiliateError, state::AppState};

pub async fn update_affiliate_status(
    state: &AppState,
    user_id: String,
    new_status: bool
) -> Result<(), AffiliateError> {
    // Sets the affiliate's active status for this user ID and reports the number of rows updated.
    let update_affiliate = sqlx::query!(
        r#"
        UPDATE "affiliate"
        SET "isActive" = $2
        WHERE "userId" = $1
        "#,
        user_id,
        new_status
    )
    .execute(&state.db)
    .await;

    match update_affiliate {
        Ok(result) if result.rows_affected() == 0 => {
            return Err(AffiliateError::NotFound)
        }
        Ok(_) => Ok(()),
        Err(error) => return Err(error.into())
    }
}
