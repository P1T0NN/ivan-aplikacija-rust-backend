use sqlx::PgPool;
use uuid::Uuid;

use crate::features::{organizations::organizations_errors::OrganizationError, user::user_types::UserId};

// The logged-in user (the caller) cancels one of their own pending join requests.
// The request is deleted, so it disappears from the organization's list; the caller can ask again later.
// JoinRequestNotFound if the caller has no request with this id (also when it is someone else's),
// JoinRequestAlreadyDecided if it was already accepted or declined.
pub async fn cancel_my_organization_join_request(
    db: &PgPool,
    caller_id: &UserId,
    join_request_id: Uuid,
) -> Result<(), OrganizationError> {
    // Deletes the join request with this id, but only if it is the caller's and still pending. Changes at most one row.
    // Returns Some(true) if it was deleted now, Some(false) if it is the caller's but already accepted or declined,
    // None if the caller has no request with this id. Err(sqlx::Error) if the database call fails.
    // How: "targetRequest" finds the caller's request (whatever its status); "cancelledRequest" deletes it only if
    // pending; the final SELECT reports whether the delete happened.
    let was_cancelled = sqlx::query_scalar!(
        r#"
        WITH "targetRequest" AS (
            SELECT "id"
            FROM "organizationJoinRequest"
            WHERE "id" = $1 AND "userId" = $2
        ),
        "cancelledRequest" AS (
            DELETE FROM "organizationJoinRequest"
            WHERE "id" = $1 AND "userId" = $2 AND "status" = 'pending'
            RETURNING "id"
        )
        SELECT EXISTS (SELECT 1 FROM "cancelledRequest") AS "was_cancelled!"
        FROM "targetRequest"
        "#,
        join_request_id,
        caller_id.0
    )
    .fetch_optional(db)
    .await?;

    match was_cancelled {
        Some(true) => Ok(()),
        Some(false) => Err(OrganizationError::JoinRequestAlreadyDecided),
        None => Err(OrganizationError::JoinRequestNotFound),
    }
}
