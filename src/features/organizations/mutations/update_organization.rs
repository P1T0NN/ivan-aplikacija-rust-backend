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

// The caller renames the organization. Only the name changes: the slug is set once, when the organization is
// created, and never changes, so links that use it keep working.
// NotAMember if the caller is not a member (or the organization is archived), InsufficientRole without edit_organization,
// InvalidName if the database refuses the name (the request's garde rules already stop that).
pub async fn update_organization(
    db: &PgPool,
    caller_id: &UserId,
    organization_id: Uuid,
    name: String,
) -> Result<(), OrganizationError> {
    // 1. The caller must be a member with the edit_organization permission.
    require_organization_permission(db, caller_id, organization_id, OrganizationPermission::EditOrganization).await?;

    // 2. Rename it.
    // Sets the organization's "name", but only while it is not archived (deleted). Changes at most one row;
    // the slug, join code and everything else stay as they are.
    // Returns how many rows were changed: 1 if renamed, 0 if it was archived in the meantime.
    // Fails with "organizationNameLength" if the name is not 1 to 100 characters (OrganizationError::InvalidName).
    let rename = sqlx::query!(
        r#"
        UPDATE "organization"
        SET "name" = $2
        WHERE "id" = $1 AND "archivedAt" IS NULL
        "#,
        organization_id,
        name
    )
    .execute(db)
    .await?;

    if rename.rows_affected() == 0 {
        return Err(OrganizationError::NotFound);
    }

    Ok(())
}
