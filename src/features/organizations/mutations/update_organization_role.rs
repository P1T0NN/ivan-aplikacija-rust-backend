use sqlx::PgPool;
use uuid::Uuid;

use crate::features::{
    organizations::{
        helpers::require_organization_permission::require_organization_permission,
        organizations_errors::OrganizationError,
        organizations_types::{OrganizationPermission, OrganizationPermissions},
        queries::fetch_organization_role_is_owner::fetch_organization_role_is_owner,
    },
    user::user_types::UserId,
};

// The caller renames a role and/or replaces its permissions. `None` leaves that part as it is.
// The default role can be renamed and have its permissions changed; only deleting it is blocked.
// NotAMember if the caller is not a member, InsufficientRole without manage_roles,
// RoleNotFound if the role is not one of this organization's roles,
// OwnerRoleLocked if it is the owner role (it always has every permission and keeps its name),
// RoleNameTaken if another role of this organization has the new name (ignoring case),
// InvalidRoleName if the new name is not 1 to 50 characters (the request's garde rules catch this first).
pub async fn update_organization_role(
    db: &PgPool,
    caller_id: &UserId,
    organization_id: Uuid,
    role_id: Uuid,
    name: Option<String>,
    permissions: Option<OrganizationPermissions>,
) -> Result<(), OrganizationError> {
    // 1. The caller must be a member with the manage_roles permission.
    require_organization_permission(db, caller_id, organization_id, OrganizationPermission::ManageRoles).await?;

    // 2. The role must be one of this organization's roles, and not the owner role.
    let role_is_owner = fetch_organization_role_is_owner(db, organization_id, role_id).await?;
    if role_is_owner {
        return Err(OrganizationError::OwnerRoleLocked);
    }


    // Updates one custom role of one organization, in one statement:
    // 1. "updatedRole": sets the role's "name" to $3, or keeps the old name when $3 is NULL (COALESCE).
    //    Finds the role by its id and its organization, and never touches the owner role ("NOT isOwner").
    //    Even with no new name this matches the role, which the next two steps need.
    // 2. "removedPermissions": when $4 (the new permission list) is not NULL, deletes the role's permissions
    //    that are not in the new list. When $4 is NULL it deletes nothing.
    // 3. "addedPermissions": inserts the permissions from the new list that the role does not have yet
    //    (ON CONFLICT DO NOTHING skips the ones it already has, DISTINCT drops a permission sent twice).
    //    When $4 is NULL, UNNEST gives no rows, so it inserts nothing.
    // Steps 2 and 3 together make the role's permissions exactly the new list, without deleting and
    // re-inserting the permissions it keeps.
    // One statement is all-or-nothing: if any part fails, nothing is changed.
    // Returns how many roles were updated: 1, or 0 if the role is gone or became the owner role since step 2.
    // Fails with "organizationRoleNameKey" if the new name is taken in this organization (OrganizationError::RoleNameTaken),
    // or "organizationRoleNameLength" if it is not 1 to 50 characters (OrganizationError::InvalidRoleName).
    // `$3::text` and `$4::"organizationPermission"[]` tell Postgres the types of the two values that can be NULL;
    // `permissions` is given to sqlx as is (moved: nothing after the query needs it).
    // `as Option<Vec<OrganizationPermission>>` is not a Rust cast here: inside sqlx::query_scalar! it tells the compile-time
    // check which Rust type to use for $4, because sqlx has no built-in mapping for our Postgres enum list.
    let updated_roles = sqlx::query_scalar!(
        r#"
        WITH "updatedRole" AS (
            UPDATE "organizationRole"
            SET "name" = COALESCE($3::text, "name")
            WHERE "id" = $1 AND "organizationId" = $2 AND NOT "isOwner"
            RETURNING "id"
        ),
        "removedPermissions" AS (
            DELETE FROM "organizationRolePermission"
            WHERE "roleId" IN (SELECT "id" FROM "updatedRole")
                AND $4::"organizationPermission"[] IS NOT NULL
                AND NOT ("permission" = ANY($4::"organizationPermission"[]))
        ),
        "addedPermissions" AS (
            INSERT INTO "organizationRolePermission" ("roleId", "permission")
            SELECT DISTINCT "updatedRole"."id", "permissionList"."permission"
            FROM "updatedRole", UNNEST($4::"organizationPermission"[]) AS "permissionList" ("permission")
            ON CONFLICT ("roleId", "permission") DO NOTHING
        )
        SELECT COUNT(*) AS "count!" FROM "updatedRole"
        "#,
        role_id,
        organization_id,
        name,
        permissions as Option<Vec<OrganizationPermission>>
    )
    .fetch_one(db)
    .await?;

    if updated_roles == 0 {
        return Err(OrganizationError::RoleNotFound);
    }

    Ok(())
}
