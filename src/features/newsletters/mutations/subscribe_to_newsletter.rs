use crate::{clock::clock_utils::clock_now, features::newsletters::{newsletters_errors::NewsletterError, newsletters_types::Newsletter}, state::AppState};

pub async fn subscribe_to_newsletter(
    state: &AppState,
    email: String
) -> Result<(), NewsletterError> {
    let now = clock_now();

    let new_newsletter: Newsletter = Newsletter { 
        email: email, 
        subscribed_at: now, 
        unsubscribed_at: None
    };

    // Checks whether the normalized email already has a subscriber row and returns one boolean.
    let check_newsletter_conflict = sqlx::query_scalar!(
        r#"
        SELECT EXISTS (
            SELECT 1
            FROM "newsletterSubscriber"
            WHERE "email" = lower(btrim($1::text))
        ) AS "already_registered!"
        "#,
        new_newsletter.email
    )
    .fetch_one(&state.db)
    .await;

    match check_newsletter_conflict {
        Ok(true) => return Err(NewsletterError::AlreadyRegistered),
        Ok(false) => {}
        Err(error) => return Err(error.into())
    };

    // Inserts a subscriber with the normalized email and reports the number of rows affected.
    let insert_newsletter = sqlx::query!(
        r#"
        INSERT INTO "newsletterSubscriber" ("email", "subscribedAt", "unsubscribedAt")
        VALUES (lower(btrim($1::text)), $2, $3)
        "#,
        new_newsletter.email,
        new_newsletter.subscribed_at,
        new_newsletter.unsubscribed_at
    )
    .execute(&state.db)
    .await;

    if let Err(error) = insert_newsletter {
        return Err(error.into());
    }

    Ok(())
}
