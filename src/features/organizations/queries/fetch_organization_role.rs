use sqlx::PgPool;
use uuid::Uuid;

use crate::features::{
    organizations::{
        helpers::check_organization_membership::check_organization_membership,
        organizations_errors::OrganizationError,
        organizations_types::{OrganizationPermissions, OrganizationRoleDetails},
    },
    user::user_types::UserId,
};

// The caller reads one role of the organization with its permissions.
// NotAMember if the caller is not a member (outsiders can't tell the organization exists),
// RoleNotFound if the role is not one of this organization's roles.
// No permission is needed: every member may see what a role allows, the same as the role list.
pub async fn fetch_organization_role(
    db: &PgPool,
    caller_id: &UserId,
    organization_id: Uuid,
    role_id: Uuid,
) -> Result<OrganizationRoleDetails, OrganizationError> {
    // 1. The caller must be a member of the organization.
    check_organization_membership(db, caller_id, organization_id).await?;

    // 2. Read the role.
    // Reads one role of one organization with the list of its permissions. Changes nothing.
    // Finds the role by its id and its organization, so a role of another organization is not found.
    // `permissions` is the role's permissions in the order the enum lists them, empty if it has none.
    // The owner role's list is always empty: "isOwner" already means every permission.
    // Returns Some(OrganizationRoleDetails { id, name, is_owner, is_default, created_at, permissions })
    // if the role exists here, None if it does not. Err(sqlx::Error) if the database call fails.
    // `AS "..."` renames each camelCase column to the struct's field name so query_as! can match them.
    // `!` tells sqlx the ARRAY(...) is never NULL (it is empty instead), and `: OrganizationPermissions`
    // decodes the Postgres array into a Vec of the Rust enum.
    let role = sqlx::query_as!(
        OrganizationRoleDetails,
        r#"
        SELECT
            "organizationRole"."id",
            "organizationRole"."name",
            "organizationRole"."isOwner" AS "is_owner",
            "organizationRole"."isDefault" AS "is_default",
            "organizationRole"."createdAt" AS "created_at",
            ARRAY(
                SELECT "organizationRolePermission"."permission"
                FROM "organizationRolePermission"
                WHERE "organizationRolePermission"."roleId" = "organizationRole"."id"
                ORDER BY "organizationRolePermission"."permission"
            ) AS "permissions!: OrganizationPermissions"
        FROM "organizationRole"
        WHERE "organizationRole"."id" = $1 AND "organizationRole"."organizationId" = $2
        "#,
        role_id,
        organization_id
    )
    .fetch_optional(db)
    .await?;

    match role {
        Some(role) => Ok(role),
        None => Err(OrganizationError::RoleNotFound),
    }
}
