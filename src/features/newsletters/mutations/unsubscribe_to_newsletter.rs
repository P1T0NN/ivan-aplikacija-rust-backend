use crate::{
    clock::clock_utils::clock_now, features::newsletters::newsletters_errors::NewsletterError, state::AppState
};

pub async fn unsubscribe_to_newsletter(
    state: &AppState,
    email: &str
) -> Result<(), NewsletterError>{
    let now = clock_now();

    // Sets the matching subscriber's unsubscribe timestamp and returns an update result, including when zero rows match.
    let update_newsletter = sqlx::query!(
        r#"
        UPDATE "newsletterSubscriber"
        SET "unsubscribedAt" = $2
        WHERE "email" = lower(btrim($1::text))
        "#,
        email,
        now
    )
    .execute(&state.db)
    .await;


    if let Err(error) = update_newsletter {
        return Err(error.into());
    }
    
    Ok(())
}
