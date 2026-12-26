use sqlx::PgPool;
use uuid::Uuid;

use crate::features::{organizations::{helpers::check_organization_membership::check_organization_membership, organizations_errors::OrganizationError, organizations_types::{OrganizationRole, OrganizationRoles}}, user::user_types::UserId};

// Every role of the organization in one list, without paging: for pickers like "Change role",
// which show all roles at once. The paginated list (fetch_organization_roles) is for the Roles screen.
pub async fn fetch_all_organization_roles(
    db: &PgPool,
    organization_id: Uuid,
    user_id: UserId
) -> Result<OrganizationRoles, OrganizationError> {
    // 1. The caller must be a member of the organization. No permission is needed:
    // every member may see which roles exist (only brief info, the permissions come with a single role).
    // NotAMember also covers an organization that does not exist, so outsiders can't tell which ones exist.
    check_organization_membership(db, &user_id, organization_id).await?;

    // 2. Read the roles.
    // Reads every role of an organization: brief info only, without their permissions. Changes nothing.
    // Same order as the paginated list: the owner role first, then the default role, then the custom roles
    // by name (A to Z, ignoring case), then "id" so the order never changes between calls.
    // Returns Ok(Vec<OrganizationRole>): one item { id, organization_id, name, is_owner, is_default, created_at }
    // per role. Err(sqlx::Error) if the database call fails.
    // `AS "..."` renames each camelCase column to the struct's field name so query_as! can match them.
    let roles = sqlx::query_as!(
        OrganizationRole,
        r#"
        SELECT
            "id",
            "organizationId" AS "organization_id",
            "name",
            "isOwner" AS "is_owner",
            "isDefault" AS "is_default",
            "createdAt" AS "created_at"
        FROM "organizationRole"
        WHERE "organizationId" = $1
        ORDER BY "isOwner" DESC, "isDefault" DESC, LOWER("name"), "id"
        "#,
        organization_id
    )
    .fetch_all(db)
    .await?;

    Ok(roles)
}
