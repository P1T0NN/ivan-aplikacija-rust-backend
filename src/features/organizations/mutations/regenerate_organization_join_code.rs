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

// The caller gives the organization a new random join code, for example because the old one leaked.
// The old code stops working at once; pending join requests made with it stay as they are.
// NotAMember if the caller is not a member, InsufficientRole without edit_organization,
// NotFound if the organization was deleted in the meantime.
// Returns the new code.
pub async fn regenerate_organization_join_code(
    db: &PgPool,
    caller_id: &UserId,
    organization_id: Uuid,
) -> Result<String, OrganizationError> {
    // 1. The caller must be a member with the edit_organization permission.
    require_organization_permission(db, caller_id, organization_id, OrganizationPermission::EditOrganization).await?;

    // 2. Make the new code.
    // Sets the organization's "joinCode" to a new random code: DEFAULT runs the column's default,
    // the database function "organizationGenerateJoinCode"() (see the join requests migration). Changes one row.
    // Returns Some(new code) if the organization exists, None if it does not. Err(sqlx::Error) if the database call fails.
    // In the practically impossible case that the new code equals another organization's code, it fails with
    // "organizationJoinCodeKey" (a 500); calling it again makes a different code.
    let join_code = sqlx::query_scalar!(
        r#"
        UPDATE "organization"
        SET "joinCode" = DEFAULT
        WHERE "id" = $1
        RETURNING "joinCode"
        "#,
        organization_id
    )
    .fetch_optional(db)
    .await?;

    let Some(join_code) = join_code else {
        return Err(OrganizationError::NotFound);
    };

    Ok(join_code)
}
