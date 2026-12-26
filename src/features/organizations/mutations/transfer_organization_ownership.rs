use sqlx::PgPool;
use uuid::Uuid;

use crate::features::{
    organizations::{
        helpers::check_organization_membership::check_organization_membership,
        organizations_errors::OrganizationError,
    },
    user::user_types::UserId,
};

// The caller (who must be the owner) hands ownership to another member of the organization (the target);
// the caller gets the default role.
// NotAMember if the caller is not a member, InsufficientRole if the caller is not the owner,
// AlreadyOwner if the caller picks themselves, MemberNotFound if the target is not a member,
// OwnershipTransferConflict if the organization changed between these checks and the transfer.
// There is no permission for this: only the owner can do it, so the check is on is_owner.
pub async fn transfer_organization_ownership(
    db: &PgPool,
    caller_id: &UserId,
    organization_id: Uuid,
    target_user_id: &UserId
) -> Result<(), OrganizationError> {
    // 1. The caller must be a member, and the owner.
    let caller_membership = check_organization_membership(db, caller_id, organization_id).await?;

    if !caller_membership.is_owner {
        return Err(OrganizationError::InsufficientRole);
    }

    // 2. The owner can not hand ownership to themselves.
    let transfers_to_self = caller_id == target_user_id;
    if transfers_to_self {
        return Err(OrganizationError::AlreadyOwner);
    }

    // 3. The new owner must be a member. NotAMember here means the *new owner* is missing, so it becomes
    // MemberNotFound ("member not found"), not "organization not found".
    match check_organization_membership(db, target_user_id, organization_id).await {
        Ok(_) => {}
        Err(OrganizationError::NotAMember) => return Err(OrganizationError::MemberNotFound),
        Err(error) => return Err(error),
    }

    // 4. Move the ownership.
    // Hands the organization's ownership from the current owner ($2) to another member ($3), in one statement.
    // Changes two rows of "organizationMember": the new owner gets the organization's owner role,
    // and the old owner gets the organization's default role (the one new members get, "Member" at first).
    // One statement is all-or-nothing, so the organization is never left with no owner or two owners.
    //   - "ownerRole" / "defaultRole" (the WITH part) look up this organization's two special role ids.
    //   - CASE picks the role per row: the old owner's row gets the default role, the new owner's row the owner role.
    //   - The EXISTS checks make it change nothing unless $2 really is the owner right now, $3 is a member,
    //     and they are different people. So it never changes just one of the two rows.
    // Returns how many rows were updated: 2 if ownership moved, 0 if any check failed
    // ($2 is not the owner, $3 is not a member, $2 and $3 are the same user, or the organization does not exist).
    let transfer_ownership = sqlx::query!(
        r#"
        WITH
            "ownerRole" AS (
                SELECT "id" FROM "organizationRole"
                WHERE "organizationId" = $1 AND "isOwner"
            ),
            "defaultRole" AS (
                SELECT "id" FROM "organizationRole"
                WHERE "organizationId" = $1 AND "isDefault"
            )
        UPDATE "organizationMember"
        SET "roleId" = CASE
            WHEN "organizationMember"."userId" = $2 THEN "defaultRole"."id"
            ELSE "ownerRole"."id"
        END
        FROM "ownerRole", "defaultRole"
        WHERE "organizationMember"."organizationId" = $1
            AND "organizationMember"."userId" IN ($2, $3)
            AND $2 <> $3
            AND EXISTS (
                SELECT 1 FROM "organizationMember" AS "currentOwner"
                WHERE "currentOwner"."organizationId" = $1
                    AND "currentOwner"."userId" = $2
                    AND "currentOwner"."roleId" = "ownerRole"."id"
            )
            AND EXISTS (
                SELECT 1 FROM "organizationMember" AS "newOwner"
                WHERE "newOwner"."organizationId" = $1
                    AND "newOwner"."userId" = $3
            )
        "#,
        organization_id,
        caller_id.0,
        target_user_id.0
    )
    .execute(db)
    .await;

    match transfer_ownership {
        Ok(row) if row.rows_affected() == 0 => Err(OrganizationError::OwnershipTransferConflict),
        Ok(_) => Ok(()),
        Err(error) => Err(error.into()),
    }
}