use sqlx::PgPool;
use uuid::Uuid;

use crate::features::{
    organizations::{
        helpers::require_organization_permission::require_organization_permission,
        organizations_types::OrganizationPermission,
    },
    sales::{sales_errors::SaleError, sales_types::SaleFieldType},
    user::user_types::UserId,
};

// The caller changes a custom field's name, type and/or whether it is optional. None leaves that part as it is.
// Sales that are already recorded keep the name and the answer they were saved with.
// Organization(NotAMember) if the caller is not in the organization (or it is archived),
// Organization(InsufficientRole) without edit_organization,
// FieldNotFound if the field is not one of this organization's,
// FieldNameTaken if another field has the same name (ignoring case),
// InvalidFieldName if the name is blank or longer than 40 characters.
pub async fn update_sale_field(
    db: &PgPool,
    caller_id: &UserId,
    organization_id: Uuid,
    field_id: Uuid,
    name: Option<String>,
    field_type: Option<SaleFieldType>,
    is_optional: Option<bool>,
) -> Result<(), SaleError> {
    // 1. The caller must be a member with the edit_organization permission.
    require_organization_permission(db, caller_id, organization_id, OrganizationPermission::EditOrganization).await?;

    // 2. Change the field.
    // Updates one row of "saleField". COALESCE keeps the current value where NULL was sent; btrim cuts off the spaces
    // around the name. Returns how many rows were updated: 1, or 0 if this organization has no field with this id.
    // Fails with "saleFieldNameKey" if the name is taken in this organization (SaleError::FieldNameTaken),
    // or "saleFieldNameLength" if the name is not 1 to 40 characters (SaleError::InvalidFieldName).
    let update = sqlx::query!(
        r#"
        UPDATE "saleField"
        SET "name" = COALESCE(btrim($3::text), "name"),
            "type" = COALESCE($4::"saleFieldType", "type"),
            "isOptional" = COALESCE($5::boolean, "isOptional")
        WHERE "id" = $1 AND "organizationId" = $2
        "#,
        field_id,
        organization_id,
        name,
        field_type as Option<SaleFieldType>,
        is_optional
    )
    .execute(db)
    .await?;

    if update.rows_affected() == 0 {
        return Err(SaleError::FieldNotFound);
    }

    Ok(())
}
