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

// The caller accepts one pending join request: the user who asked becomes a member with the default role,
// and the request is marked accepted by the caller.
// NotAMember if the caller is not a member, InsufficientRole without manage_join_requests,
// JoinRequestNotFound if this organization has no request with this id,
// JoinRequestAlreadyDecided if it was already accepted or declined,
// AlreadyMember if the user joined some other way in the meantime (for example through an invitation);
// the request then stays pending and can be declined.
pub async fn accept_organization_join_request(
    db: &PgPool,
    caller_id: &UserId,
    organization_id: Uuid,
    join_request_id: Uuid,
) -> Result<(), OrganizationError> {
    // 1. The caller must be a member with the manage_join_requests permission.
    require_organization_permission(db, caller_id, organization_id, OrganizationPermission::ManageJoinRequests).await?;

    // 2. The request must exist in this organization and still be pending.
    // Reads whether the join request with this id, in this organization, is still pending. Changes nothing.
    // Returns Some(true) if pending, Some(false) if already accepted or declined,
    // None if this organization has no request with this id. Err(sqlx::Error) if the database call fails.
    let is_pending = sqlx::query_scalar!(
        r#"
        SELECT ("status" = 'pending') AS "is_pending!"
        FROM "organizationJoinRequest"
        WHERE "id" = $1 AND "organizationId" = $2
        "#,
        join_request_id,
        organization_id
    )
    .fetch_optional(db)
    .await?;

    let Some(is_pending) = is_pending else {
        return Err(OrganizationError::JoinRequestNotFound);
    };

    if !is_pending {
        return Err(OrganizationError::JoinRequestAlreadyDecided);
    }

    // 3. Mark the request accepted and add the member.
    // In one statement:
    // 1. "acceptedRequest": sets the request's "status" to 'accepted', "decidedBy" to the caller and "decidedAt" to now,
    //    but only if it is still pending (step 2 checked that, this repeats it in case someone else accepted or
    //    declined it in the meantime). Returns the request's organization and user.
    // 2. inserts one row into "organizationMember": that user joins the organization with its default role
    //    (the role with "isDefault"), joined now.
    // One statement is all-or-nothing: if the insert fails, the request is not marked accepted either.
    // Returns Some(user id) if the user joined, None if the request was decided by someone else meanwhile.
    // Fails with "organizationMemberPkey" if the user is already a member (OrganizationError::AlreadyMember).
    let joined_user_id = sqlx::query_scalar!(
        r#"
        WITH "acceptedRequest" AS (
            UPDATE "organizationJoinRequest"
            SET "status" = 'accepted', "decidedBy" = $3, "decidedAt" = $4
            WHERE "id" = $1 AND "organizationId" = $2 AND "status" = 'pending'
            RETURNING "organizationId", "userId"
        )
        INSERT INTO "organizationMember" ("organizationId", "userId", "roleId", "createdAt")
        SELECT "acceptedRequest"."organizationId", "acceptedRequest"."userId", "organizationRole"."id", $4
        FROM "acceptedRequest"
        JOIN "organizationRole"
            ON "organizationRole"."organizationId" = "acceptedRequest"."organizationId"
            AND "organizationRole"."isDefault"
        RETURNING "userId"
        "#,
        join_request_id,
        organization_id,
        caller_id.0,
        clock_now()
    )
    .fetch_optional(db)
    .await?;

    // Nobody joined: another request accepted or declined it between step 2 and now.
    if joined_user_id.is_none() {
        return Err(OrganizationError::JoinRequestAlreadyDecided);
    }

    Ok(())
}
