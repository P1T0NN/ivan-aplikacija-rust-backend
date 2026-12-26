use sqlx::PgPool;

use crate::features::user::{user_errors::UserError, user_types::{User, UserId}};

pub async fn fetch_users(
    db: &PgPool,
    limit: i64,
    offset: i64,
) -> Result<(Vec<User>, i64), UserError> {
    // Reads one page of users in ID order and returns their profile fields without changing any rows.
    let users = match sqlx::query_as!(
        User,
        r#"
        SELECT "id" AS "id: UserId", "name", "email", "emailVerified" AS "email_verified", "image",
               "createdAt" AS "created_at!",
               "updatedAt" AS "updated_at!"
        FROM "user"
        ORDER BY "id"
        LIMIT $1 OFFSET $2
        "#,
        limit,
        offset,
    )
    .fetch_all(db)
    .await
    {
        Ok(users) => users,
        Err(error) => return Err(error.into()),
    };

    // Counts all users and returns a single number without changing or returning any user rows.
    let total = match sqlx::query_scalar!(r#"SELECT COUNT(*) AS "total!" FROM "user""#)
        .fetch_one(db)
        .await
    {
        Ok(total) => total,
        Err(error) => return Err(error.into()),
    };

    Ok((users, total))
}
