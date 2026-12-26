use sqlx::PgPool;
use uuid::Uuid;

use crate::features::{
    audit_logs::mutations::record_audit_event::record_audit_event,
    background_queue::{background_queue_types::BackgroundQueue, utils::fire_and_forget::fire_and_forget},
    organizations::{
        helpers::require_organization_permission::require_organization_permission,
        organizations_types::OrganizationPermission,
    },
    sales::sales_errors::SaleError,
    user::user_types::UserId,
};

// The caller deletes a custom field. Sales that are already recorded keep their answers to it.
// Organization(NotAMember) if the caller is not in the organization (or it is archived),
// Organization(InsufficientRole) without edit_organization,
// FieldNotFound if the field is not one of this organization's.
pub async fn delete_sale_field(
    db: &PgPool,
    background_queue: BackgroundQueue,
    caller_id: &UserId,
    organization_id: Uuid,
    field_id: Uuid,
) -> Result<(), SaleError> {
    // 1. The caller must be a member with the edit_organization permission.
    require_organization_permission(db, caller_id, organization_id, OrganizationPermission::EditOrganization).await?;

    // 2. Delete the field.
    // Deletes one row of "saleField". The other fields keep their positions (a gap changes nothing in the order).
    // Returns how many rows were deleted: 1, or 0 if this organization has no field with this id.
    // Err(sqlx::Error) if the database call fails.
    let delete = sqlx::query!(
        r#"
        DELETE FROM "saleField"
        WHERE "id" = $1 AND "organizationId" = $2
        "#,
        field_id,
        organization_id
    )
    .execute(db)
    .await?;

    if delete.rows_affected() == 0 {
        return Err(SaleError::FieldNotFound);
    }

    // 3. Record who deleted the field, on the background queue (best effort, see AuditLogsSystemDesign.md).
    let audit_task = record_audit_event(
        db,
        caller_id.clone(),
        "sale_field.deleted".to_string(),
        "sale_field".to_string(),
        field_id.to_string(),
    );
    fire_and_forget(background_queue, audit_task);

    Ok(())
}
