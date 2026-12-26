use sqlx::PgPool;

use crate::features::{
    organizations::{organizations_errors::OrganizationError, organizations_types::OwnedOrganization},
    user::user_types::UserId,
};

// Every organization the caller owns, for the "Delete account" screen. Active ones block deleting the account
// (transfer or delete them first); archived ones are listed too, because deleting the account deletes them for good.
// No paging: one user rarely owns many organizations.
pub async fn fetch_my_owned_organizations(
    db: &PgPool,
    user_id: &UserId,
) -> Result<Vec<OwnedOrganization>, OrganizationError> {
    // Reads the organizations where the caller's membership has the owner role, archived ones included. Changes nothing.
    // Sorted with active organizations first, then archived ones, each by name (A to Z, ignoring case), then id.
    // Returns Ok(Vec<OwnedOrganization>): one item { id, name, is_archived } per organization, empty if they own none.
    // Err(sqlx::Error) if the database call fails.
    // `AS "is_archived!"`: the comparison is never NULL, so the field is `bool`, not `Option<bool>`.
    let organizations = sqlx::query_as!(
        OwnedOrganization,
        r#"
        SELECT
            "organization"."id",
            "organization"."name",
            ("organization"."archivedAt" IS NOT NULL) AS "is_archived!"
        FROM "organizationMember"
        JOIN "organizationRole" ON "organizationRole"."id" = "organizationMember"."roleId"
        JOIN "organization" ON "organization"."id" = "organizationMember"."organizationId"
        WHERE "organizationMember"."userId" = $1 AND "organizationRole"."isOwner"
        ORDER BY "organization"."archivedAt" IS NOT NULL, LOWER("organization"."name"), "organization"."id"
        "#,
        user_id.0
    )
    .fetch_all(db)
    .await?;

    Ok(organizations)
}
