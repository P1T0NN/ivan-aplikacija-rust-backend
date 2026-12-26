use sqlx::PgPool;
use uuid::Uuid;

use crate::features::{organizations::{helpers::check_organization_membership::check_organization_membership, organizations_errors::OrganizationError, organizations_types::{OrganizationRole, OrganizationRoles}}, user::user_types::UserId};

pub async fn fetch_organization_roles(
    db: &PgPool,
    organization_id: Uuid,
    user_id: UserId,
    limit: i64,
    offset: i64
) -> Result<(OrganizationRoles, i64), OrganizationError> {
    // 1. The caller must be a member of the organization. No permission is needed:
    // every member may see which roles exist (only brief info, the permissions come with a single role).
    // NotAMember also covers an organization that does not exist, so outsiders can't tell which ones exist.
    check_organization_membership(db, &user_id, organization_id).await?;

    // 2. Read the roles.
    // Reads one page of an organization's roles: brief info only, without their permissions. Changes nothing.
    // Sorted with the owner role first, then the default role, then the custom roles by name (A to Z, ignoring case).
    // Two roles can't have the same name in one organization, but "id" is added at the end anyway,
    // so the order never changes between calls and every role lands on exactly one page.
    // LIMIT $2 OFFSET $3: skips `offset` roles and returns at most `limit` (from calculate_offset_pagination).
    // Returns Ok(Vec<OrganizationRole>): one item { id, organization_id, name, is_owner, is_default, created_at }
    // per role on this page, or an empty Vec past the last page. Err(sqlx::Error) if the database call fails.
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
        LIMIT $2 OFFSET $3
        "#,
        organization_id,
        limit,
        offset
    )
    .fetch_all(db)
    .await?;

    // Counts all roles of the organization (every page, not just this one). Changes nothing.
    // Returns Ok(number of roles), 0 if the organization does not exist. Err(sqlx::Error) if the database call fails.
    // `AS "total!"`: COUNT(*) never returns NULL, so the result is i64, not Option<i64>.
    let total = sqlx::query_scalar!(
        r#"
        SELECT COUNT(*) AS "total!"
        FROM "organizationRole"
        WHERE "organizationId" = $1
        "#,
        organization_id
    )
    .fetch_one(db)
    .await?;

    Ok((roles, total))
}