use sqlx::PgPool;

use crate::features::{
    pagination::{
        pagination_config::PAGINATION_CONFIG,
        utils::calculate_cursor_pagination::calculate_cursor_pagination,
    },
    user::{user_errors::UserError, user_types::{User, UserId}},
};

pub async fn fetch_users_cursor(
    db: &PgPool,
    after_id: Option<&str>,
) -> Result<(Vec<User>, Option<String>, i64), UserError> {
    let page_size = PAGINATION_CONFIG.max_page_size;
    let fetch_limit = i64::from(page_size) + 1;

    // Reads users in ID order, starting after the cursor when present, and returns up to one
    // extra row to detect another page. It does not change any rows.
    let users = match sqlx::query_as!(
        User,
        r#"
        SELECT "id" AS "id: UserId", "name", "email", "emailVerified" AS "email_verified", "image",
               "createdAt" AS "created_at!",
               "updatedAt" AS "updated_at!"
        FROM "user"
        WHERE ($1::text IS NULL OR "id" > $1)
        ORDER BY "id"
        LIMIT $2
        "#,
        after_id,
        fetch_limit,
    )
    .fetch_all(db)
    .await
    {
        Ok(users) => users,
        Err(error) => return Err(error.into()),
    };

    let (users, next_cursor) = calculate_cursor_pagination(users, page_size as usize, |user| user.id.0.clone());

    // Counts up to 100 users across the whole list and returns the count without changing any rows.
    let total = match sqlx::query_scalar!(
        r#"
        SELECT COUNT(*) AS "total!"
        FROM (SELECT 1 FROM "user" LIMIT $1) AS counted_users
        "#,
        i64::from(PAGINATION_CONFIG.cursor_count_limit),
    )
    .fetch_one(db)
    .await
    {
        Ok(total) => total,
        Err(error) => return Err(error.into()),
    };

    Ok((users, next_cursor, total))
}
