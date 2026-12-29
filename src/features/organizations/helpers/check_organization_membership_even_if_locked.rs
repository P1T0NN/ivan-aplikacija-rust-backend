use sqlx::PgPool;
use uuid::Uuid;

use crate::features::{organizations::{organizations_errors::OrganizationError, organizations_types::{OrganizationMembership, OrganizationPermissions}}, user::user_types::UserId};

// The user must be a member of the organization. Returns their role and permissions.
// Also works while the organization is locked because it isn't paid for, so only use it for the few things that must still
// work then: seeing and changing the subscription, archiving, and leaving. Everything else uses
// check_organization_membership, which calls this one and then refuses a locked organization.
// NotAMember if the user is not a member (or the organization is archived).
pub async fn check_organization_membership_even_if_locked(
    db: &PgPool,
    user_id: &UserId,
    organization_id: Uuid
) -> Result<OrganizationMembership, OrganizationError> {
    // Looks up the user's role in one organization: its id, whether it is the owner role, and its permissions.
    // Changes nothing.
    // Finds the member row by its primary key ("organizationId", "userId"), their role by the role's primary key,
    // and the role's permissions by the primary key of "organizationRolePermission" (it starts with "roleId"),
    // so it is only index lookups.
    // `permissions` is the list of the role's permissions, in the order the enum lists them, and empty if it has none. The owner role's
    // list is always empty: "isOwner" already means every permission.
    // An archived (deleted) organization counts as missing: the JOIN on "organization" only keeps it while
    // "archivedAt" is NULL. So every endpoint that checks membership answers "organization not found" for it,
    // even to its owner (restore_organization does its own check instead).
    // Returns Ok(Some(OrganizationMembership { role_id, is_owner, permissions })) if the user is a member,
    // Ok(None) if they are not (or the organization does not exist or is archived),
    // and Err(sqlx::Error) if the database call fails.
    // The `!` in `AS "role_id!"` tells sqlx the column is never NULL, so the field is `Uuid`, not `Option<Uuid>`
    // (sqlx can't always prove that by itself across a JOIN).
    // `: OrganizationPermissions` (a Vec<OrganizationPermission>) tells sqlx to decode the Postgres array
    // into a Vec of the Rust enum.
    let membership_role = sqlx::query_as!(
        OrganizationMembership,
        r#"
        SELECT
            "organizationRole"."id" AS "role_id!",
            "organizationRole"."isOwner" AS "is_owner!",
            ARRAY(
                SELECT "organizationRolePermission"."permission"
                FROM "organizationRolePermission"
                WHERE "organizationRolePermission"."roleId" = "organizationRole"."id"
                ORDER BY "organizationRolePermission"."permission"
            ) AS "permissions!: OrganizationPermissions"
        FROM "organizationMember"
        JOIN "organizationRole" ON "organizationRole"."id" = "organizationMember"."roleId"
        JOIN "organization"
            ON "organization"."id" = "organizationMember"."organizationId"
            AND "organization"."archivedAt" IS NULL
        WHERE "organizationMember"."organizationId" = $1 AND "organizationMember"."userId" = $2
        "#,
        organization_id,
        user_id.0.as_str()
    )
    .fetch_optional(db)
    .await;

    // NOTE FOR ME: No `return` needed on the Err arms: this match is the last expression in the function,
    // so whatever arm runs becomes the function's return value. If it were `let something = match ... { ... };`
    // with more code after it, the Err arms would need `return Err(...)`, otherwise `something` would hold the
    // error and the function would keep going.
    match membership_role {
        Ok(None) => Err(OrganizationError::NotAMember),
        Ok(Some(membership)) => Ok(OrganizationMembership { 
            role_id: membership.role_id, 
            is_owner: membership.is_owner,
            permissions:  membership.permissions
        }),
        Err(error) => Err(error.into())
    }
}
