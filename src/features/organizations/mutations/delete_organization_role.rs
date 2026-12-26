use sqlx::PgPool;
use uuid::Uuid;

use crate::features::{
    organizations::{
        helpers::require_organization_permission::require_organization_permission,
        organizations_errors::OrganizationError,
        organizations_types::OrganizationPermission,
    },
    user::user_types::UserId,
};

// The caller deletes a custom role of the organization. Its permissions go with it.
// NotAMember if the caller is not a member, InsufficientRole without manage_roles,
// RoleNotFound if the role is not one of this organization's roles,
// OwnerRoleLocked if it is the owner role, DefaultRoleRequired if it is the default role (the one new members get),
// RoleInUse if members still have this role (they have to be moved to another role first).
pub async fn delete_organization_role(
    db: &PgPool,
    caller_id: &UserId,
    organization_id: Uuid,
    role_id: Uuid,
) -> Result<(), OrganizationError> {
    // 1. The caller must be a member with the manage_roles permission.
    require_organization_permission(db, caller_id, organization_id, OrganizationPermission::ManageRoles).await?;

    // 2. The role must be one of this organization's roles, and neither the owner role nor the default role.
    // Looks up one role of one organization and reads whether it is the owner role and whether it is the default role.
    // Changes nothing. Finds the role by its id and its organization, so a role of another organization is not found.
    // Returns Some({ is_owner, is_default }) if the role exists here, None if it does not.
    // Err(sqlx::Error) if the database call fails.
    let role = sqlx::query!(
        r#"
        SELECT "isOwner" AS "is_owner", "isDefault" AS "is_default"
        FROM "organizationRole"
        WHERE "id" = $1 AND "organizationId" = $2
        "#,
        role_id,
        organization_id
    )
    .fetch_optional(db)
    .await?;

    let Some(role) = role else {
        return Err(OrganizationError::RoleNotFound);
    };

    if role.is_owner {
        return Err(OrganizationError::OwnerRoleLocked);
    }

    if role.is_default {
        return Err(OrganizationError::DefaultRoleRequired);
    }

    // 3. Delete the role.
    // Deletes one custom role of one organization. Its rows in "organizationRolePermission" are deleted with it
    // (their foreign key has ON DELETE CASCADE). The members, the organization and its other roles stay.
    // "NOT isOwner AND NOT isDefault" repeats step 2's checks, so the owner or default role is never deleted here.
    // Returns how many roles were deleted: 1, or 0 if the role is gone (or changed) since step 2.
    // Fails with "organizationRoleInUse" if members still have this role: the "organizationRoleBlockDeleteInUse"
    // trigger refuses it, and From<sqlx::Error> turns it into OrganizationError::RoleInUse.
    let delete_role = sqlx::query!(
        r#"
        DELETE FROM "organizationRole"
        WHERE "id" = $1 AND "organizationId" = $2 AND NOT "isOwner" AND NOT "isDefault"
        "#,
        role_id,
        organization_id
    )
    .execute(db)
    .await;

    match delete_role {
        Ok(result) if result.rows_affected() == 0 => Err(OrganizationError::RoleNotFound),
        Ok(_) => Ok(()),
        Err(error) => Err(error.into()),
    }
}
