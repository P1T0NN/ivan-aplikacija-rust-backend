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

// The caller reads the organization's current join code, so they can share it.
// NotAMember if the caller is not a member, InsufficientRole without edit_organization
// (whoever may regenerate the code may see it), NotFound if the organization was deleted in the meantime.
// Returns the code.
pub async fn fetch_organization_join_code(
    db: &PgPool,
    caller_id: &UserId,
    organization_id: Uuid,
) -> Result<String, OrganizationError> {
    // 1. The caller must be a member with the edit_organization permission.
    require_organization_permission(db, caller_id, organization_id, OrganizationPermission::EditOrganization).await?;

    // 2. Read the code.
    // Reads the organization's "joinCode". Changes nothing.
    // Returns Some(code) if the organization exists, None if it does not. Err(sqlx::Error) if the database call fails.
    let join_code = sqlx::query_scalar!(
        r#"
        SELECT "joinCode"
        FROM "organization"
        WHERE "id" = $1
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
