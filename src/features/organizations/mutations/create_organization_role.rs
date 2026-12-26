use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    clock::clock_utils::clock_now,
    features::{
        organizations::{
            helpers::require_organization_permission::require_organization_permission,
            organizations_errors::OrganizationError,
            organizations_types::{OrganizationPermission, OrganizationPermissions},
        },
        user::user_types::UserId,
    },
};

// The caller creates a custom role in the organization with a name and a list of permissions.
// The new role is never the owner role or the default role ("isOwner" and "isDefault" stay false).
// NotAMember if the caller is not a member, InsufficientRole without manage_roles,
// RoleNameTaken if another role of this organization has the same name (ignoring case),
// InvalidRoleName if the name is not 1 to 50 characters (the request's garde rules catch this first).
// Returns the new role's id.
pub async fn create_organization_role(
    db: &PgPool,
    caller_id: &UserId,
    organization_id: Uuid,
    name: String,
    permissions: OrganizationPermissions,
) -> Result<Uuid, OrganizationError> {
    // 1. The caller must be a member with the manage_roles permission.
    require_organization_permission(db, caller_id, organization_id, OrganizationPermission::ManageRoles).await?;

    // 2. Create the role and its permissions.
    let role_id = Uuid::now_v7();
    let now = clock_now();

    // Creates one custom role and gives it its permissions, in one statement:
    // 1. inserts one row into "organizationRole" with the given id, organization, name and createdAt
    //    ("isOwner" and "isDefault" keep their default, false),
    // 2. inserts one row into "organizationRolePermission" per permission in $5 (a list).
    //    UNNEST turns the list into rows; DISTINCT drops a permission sent twice, which would otherwise
    //    break the table's primary key ("roleId", "permission"). An empty list inserts no permission rows.
    // One statement is all-or-nothing: if any insert fails, no row is saved.
    // Returns nothing but the number of permission rows inserted.
    // Fails with "organizationRoleNameKey" if the name is taken in this organization (OrganizationError::RoleNameTaken),
    // or "organizationRoleNameLength" if the name is not 1 to 50 characters (OrganizationError::InvalidRoleName).
    // `$5::"organizationPermission"[]` tells Postgres the list holds values of the permission enum;
    // `permissions` is given to sqlx as is (moved: nothing after the query needs it).
    // `as Vec<OrganizationPermission>` is not a Rust cast here: inside sqlx::query! it tells the compile-time check
    // which Rust type to use for $5, because sqlx has no built-in mapping for our Postgres enum list.
    let insert_role = sqlx::query!(
        r#"
        WITH "newRole" AS (
            INSERT INTO "organizationRole" ("id", "organizationId", "name", "createdAt")
            VALUES ($1, $2, $3, $4)
            RETURNING "id"
        )
        INSERT INTO "organizationRolePermission" ("roleId", "permission")
        SELECT DISTINCT "newRole"."id", "permissionList"."permission"
        FROM "newRole", UNNEST($5::"organizationPermission"[]) AS "permissionList" ("permission")
        "#,
        role_id,
        organization_id,
        name,
        now,
        permissions as Vec<OrganizationPermission>
    )
    .execute(db)
    .await;

    match insert_role {
        Ok(_) => Ok(role_id),
        Err(error) => Err(error.into()),
    }
}
