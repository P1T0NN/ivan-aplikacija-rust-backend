use crate::{features::{affiliates::affiliates_errors::AffiliateError, user::user_types::UserId}, state::AppState};

pub async fn delete_affiliate(
    state: &AppState,
    user_id: UserId
) -> Result<(), AffiliateError> {
    // Deletes the affiliate for this user ID and reports the number of rows deleted.
    let delete_affiliate = sqlx::query!(
        r#"
        DELETE FROM "affiliate"
        WHERE "userId" = $1
        "#,
        user_id.0
    )
    .execute(&state.db)
    .await;

    match delete_affiliate {
        Ok(result) if result.rows_affected() == 0 => {
            Err(AffiliateError::NotFound)
        },
        Ok(_) => Ok(()),
        Err(error) => Err(error.into()),
    }
}
