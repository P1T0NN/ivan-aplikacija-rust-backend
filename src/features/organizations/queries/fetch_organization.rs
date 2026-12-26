use sqlx::PgPool;
use uuid::Uuid;

use crate::features::{
    organizations::{
        helpers::check_organization_membership::check_organization_membership,
        organizations_errors::OrganizationError,
        organizations_types::{OrganizationCurrency, OrganizationDetails},
    },
    user::user_types::UserId,
};

// The caller reads one organization's data and their own role in it.
// Any member may read it. NotAMember if the caller is not a member, or the organization doesn't exist or is
// archived (deleted): all three answer "organization not found", so outsiders can't tell which organizations exist.
pub async fn fetch_organization(
    db: &PgPool,
    caller_id: &UserId,
    organization_id: Uuid,
) -> Result<OrganizationDetails, OrganizationError> {
    // 1. The caller must be a member. This also gives their role's id, owner flag and permissions.
    let membership = check_organization_membership(db, caller_id, organization_id).await?;

    // 2. Read the organization and the name of the caller's role.
    // Reads the organization with this id (by its primary key) and the caller's role (by its primary key). Changes nothing.
    // Returns Some({ id, name, slug, currency, time_zone, created_at, role_name }) if found, None if the organization was
    // archived or deleted between step 1 and now. Err(sqlx::Error) if the database call fails.
    let organization = sqlx::query!(
        r#"
        SELECT
            "organization"."id",
            "organization"."name",
            "organization"."slug",
            "organization"."currency" AS "currency: OrganizationCurrency",
            "organization"."timeZone" AS "time_zone",
            "organization"."createdAt" AS "created_at",
            "organizationRole"."name" AS "role_name"
        FROM "organization"
        JOIN "organizationRole"
            ON "organizationRole"."id" = $2
            AND "organizationRole"."organizationId" = "organization"."id"
        WHERE "organization"."id" = $1 AND "organization"."archivedAt" IS NULL
        "#,
        organization_id,
        membership.role_id
    )
    .fetch_optional(db)
    .await?;

    let Some(organization) = organization else {
        return Err(OrganizationError::NotFound);
    };

    Ok(OrganizationDetails {
        id: organization.id,
        name: organization.name,
        slug: organization.slug,
        currency: organization.currency,
        time_zone: organization.time_zone,
        created_at: organization.created_at,
        role_id: membership.role_id,
        role_name: organization.role_name,
        is_owner: membership.is_owner,
        permissions: membership.permissions,
    })
}
