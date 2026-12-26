use sqlx::PgPool;
use uuid::Uuid;

use crate::features::organizations::organizations_errors::OrganizationError;

pub async fn fetch_organization_role_is_owner(
    db: &PgPool,
    organization_id: Uuid,
    role_id: Uuid,
) -> Result<bool, OrganizationError> {
    // Looks up one role of one organization and reads whether it is the owner role.
    // Changes nothing. Finds the role by its id and its organization, so a role of another organization is not found.
    // Returns Some(true) for the owner role, Some(false) for any other role, and None if no such role exists here.
    let role_is_owner = sqlx::query_scalar!(
        r#"
        SELECT "isOwner"
        FROM "organizationRole"
        WHERE "id" = $1 AND "organizationId" = $2
        "#,
        role_id,
        organization_id
    )
    .fetch_optional(db)
    .await;

    match role_is_owner {
        Ok(Some(is_owner)) => Ok(is_owner),
        Ok(None) => Err(OrganizationError::RoleNotFound),
        Err(error) => Err(error.into()),
    }
}
