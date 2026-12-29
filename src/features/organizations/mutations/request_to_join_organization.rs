use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    clock::clock_utils::clock_now,
    features::{
        organizations::organizations_errors::OrganizationError,
        subscriptions::helpers::check_organization_locked::check_organization_locked, user::user_types::UserId,
    },
};

// The logged-in user (the caller) asks to join the organization whose join code they typed.
// Saves a pending join request; a member with 'manage_join_requests' later accepts or declines it.
// JoinCodeNotFound if no organization has this code, AlreadyMember if the caller is already in it,
// JoinRequestAlreadyPending if the caller already has a request there that nobody decided yet,
// Locked if the organization isn't paid for.
// `payments_enabled` is SUBSCRIPTION_PAYMENTS_ENABLED, passed in so the tests can check both.
// Returns nothing: the endpoint answers 201 Created.
pub async fn request_to_join_organization(
    db: &PgPool,
    caller_id: &UserId,
    join_code: &str,
    payments_enabled: bool,
) -> Result<(), OrganizationError> {
    // Codes are stored in uppercase; "k7qm4xpa" typed by hand still finds "K7QM4XPA".
    let join_code = join_code.trim().to_uppercase();

    // 1. Find the organization and whether the caller is already in it.
    // Reads the organization whose "joinCode" matches, plus whether the caller is already one of its members.
    // Changes nothing. "joinCode" is unique, so at most one organization matches.
    // An archived (deleted) organization is skipped, so its code works like a wrong code.
    // Returns Some({ id, is_member }) if found, None if no active organization has this code.
    // Err(sqlx::Error) if the database call fails.
    let organization = sqlx::query!(
        r#"
        SELECT
            "organization"."id",
            EXISTS (
                SELECT 1 FROM "organizationMember"
                WHERE "organizationMember"."organizationId" = "organization"."id"
                    AND "organizationMember"."userId" = $2
            ) AS "is_member!"
        FROM "organization"
        WHERE "joinCode" = $1 AND "archivedAt" IS NULL
        "#,
        join_code,
        caller_id.0
    )
    .fetch_optional(db)
    .await?;

    let Some(organization) = organization else {
        return Err(OrganizationError::JoinCodeNotFound);
    };

    if organization.is_member {
        return Err(OrganizationError::AlreadyMember);
    }

    let is_locked = check_organization_locked(db, organization.id, payments_enabled).await?;

    if is_locked {
        return Err(OrganizationError::Locked);
    }

    // 2. Save the request.
    // Inserts one row into "organizationJoinRequest": the caller asks to join the organization, status 'pending'
    // (the column default), created now. Returns nothing.
    // Fails with "organizationJoinRequestPendingKey" if the caller already has a pending request there
    // (OrganizationError::JoinRequestAlreadyPending).
    let join_request_id = Uuid::now_v7();

    sqlx::query!(
        r#"
        INSERT INTO "organizationJoinRequest" ("id", "organizationId", "userId", "createdAt")
        VALUES ($1, $2, $3, $4)
        "#,
        join_request_id,
        organization.id,
        caller_id.0,
        clock_now()
    )
    .execute(db)
    .await?;

    Ok(())
}
