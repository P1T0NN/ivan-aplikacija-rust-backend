use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    clock::clock_utils::clock_now,
    features::{
        organizations::{
            helpers::require_organization_permission::require_organization_permission,
            organizations_types::OrganizationPermission,
        },
        sales::{sales_config::MAX_SALE_FIELDS, sales_errors::SaleError, sales_types::SaleFieldType},
        user::user_types::UserId,
    },
};

// The caller adds a custom field to the organization's "Record a Sale" page. It becomes the last one.
// Organization(NotAMember) if the caller is not in the organization (or it is archived),
// Organization(InsufficientRole) without edit_organization,
// TooManyFields if the organization already has MAX_SALE_FIELDS,
// FieldNameTaken if another field has the same name (ignoring case),
// InvalidFieldName if the name is blank or longer than 40 characters.
// Returns the new field's id.
pub async fn create_sale_field(
    db: &PgPool,
    caller_id: &UserId,
    organization_id: Uuid,
    name: String,
    field_type: SaleFieldType,
    is_optional: bool,
) -> Result<Uuid, SaleError> {
    // 1. The caller must be a member with the edit_organization permission.
    require_organization_permission(db, caller_id, organization_id, OrganizationPermission::EditOrganization).await?;

    // 2. Everything below is one transaction that holds a lock on the organization, so two people adding a field at the
    // same moment go one after the other and can't pass the limit together.
    let mut transaction = db.begin().await?;

    // Locks the organization's row until the transaction ends. Changes nothing and returns nothing.
    // NO KEY UPDATE: other people can still record sales meanwhile.
    sqlx::query!(r#"SELECT "id" FROM "organization" WHERE "id" = $1 FOR NO KEY UPDATE"#, organization_id)
        .fetch_optional(&mut *transaction)
        .await?;

    // Counts the organization's custom fields and finds the position after the last one (0 if there are none).
    // Changes nothing. Always returns one row { count, next_position }. Err(sqlx::Error) if the database call fails.
    let existing = sqlx::query!(
        r#"
        SELECT COUNT(*) AS "count!", COALESCE(MAX("position") + 1, 0) AS "next_position!"
        FROM "saleField"
        WHERE "organizationId" = $1
        "#,
        organization_id
    )
    .fetch_one(&mut *transaction)
    .await?;

    if existing.count >= MAX_SALE_FIELDS {
        return Err(SaleError::TooManyFields);
    }

    // 3. Add the field.
    // Inserts one row into "saleField". btrim cuts off the spaces around the name. Returns nothing.
    // Fails with "saleFieldNameKey" if the name is taken in this organization (SaleError::FieldNameTaken),
    // or "saleFieldNameLength" if the name is not 1 to 40 characters (SaleError::InvalidFieldName).
    let field_id = Uuid::now_v7();
    sqlx::query!(
        r#"
        INSERT INTO "saleField" ("id", "organizationId", "name", "type", "isOptional", "position", "createdAt")
        VALUES ($1, $2, btrim($3::text), $4::"saleFieldType", $5, $6, $7)
        "#,
        field_id,
        organization_id,
        name,
        field_type as SaleFieldType,
        is_optional,
        existing.next_position,
        clock_now()
    )
    .execute(&mut *transaction)
    .await?;

    transaction.commit().await?;

    Ok(field_id)
}
