use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    clock::clock_utils::clock_now,
    features::{
        organizations::{
            helpers::require_organization_permission::require_organization_permission,
            organizations_errors::OrganizationError,
            organizations_types::OrganizationPermission,
        },
        user::user_types::UserId,
    },
};

// The caller declines one pending join request. The request is kept, marked declined by the caller;
// the user who asked may ask again later with the join code.
// NotAMember if the caller is not a member, InsufficientRole without manage_join_requests,
// JoinRequestNotFound if this organization has no request with this id,
// JoinRequestAlreadyDecided if it was already accepted or declined.
pub async fn decline_organization_join_request(
    db: &PgPool,
    caller_id: &UserId,
    organization_id: Uuid,
    join_request_id: Uuid,
) -> Result<(), OrganizationError> {
    // 1. The caller must be a member with the manage_join_requests permission.
    require_organization_permission(db, caller_id, organization_id, OrganizationPermission::ManageJoinRequests).await?;

    // 2. Mark the request declined.
    // Sets the request's "status" to 'declined', "decidedBy" to the caller and "decidedAt" to now,
    // but only if it is in this organization and still pending. Changes at most one row.
    // Returns Some(true) if it was declined now, Some(false) if it exists but was already accepted or declined,
    // None if this organization has no request with this id. Err(sqlx::Error) if the database call fails.
    // How: "targetRequest" reads the request (whatever its status); "declinedRequest" updates it only if pending;
    // the final SELECT reports whether the update happened.
    let was_declined = sqlx::query_scalar!(
        r#"
        WITH "targetRequest" AS (
            SELECT "id"
            FROM "organizationJoinRequest"
            WHERE "id" = $1 AND "organizationId" = $2
        ),
        "declinedRequest" AS (
            UPDATE "organizationJoinRequest"
            SET "status" = 'declined', "decidedBy" = $3, "decidedAt" = $4
            WHERE "id" = $1 AND "organizationId" = $2 AND "status" = 'pending'
            RETURNING "id"
        )
        SELECT EXISTS (SELECT 1 FROM "declinedRequest") AS "was_declined!"
        FROM "targetRequest"
        "#,
        join_request_id,
        organization_id,
        caller_id.0,
        clock_now()
    )
    .fetch_optional(db)
    .await?;

    match was_declined {
        Some(true) => Ok(()),
        Some(false) => Err(OrganizationError::JoinRequestAlreadyDecided),
        None => Err(OrganizationError::JoinRequestNotFound),
    }
}
