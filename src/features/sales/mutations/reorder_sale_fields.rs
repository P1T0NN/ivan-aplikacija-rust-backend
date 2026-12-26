use std::collections::HashSet;

use sqlx::PgPool;
use uuid::Uuid;

use crate::features::{
    organizations::{
        helpers::require_organization_permission::require_organization_permission,
        organizations_types::OrganizationPermission,
    },
    sales::sales_errors::SaleError,
    user::user_types::UserId,
};

// The caller puts the organization's custom fields in a new order: `field_ids` is every field's id, the first one on top.
// Organization(NotAMember) if the caller is not in the organization (or it is archived),
// Organization(InsufficientRole) without edit_organization,
// FieldsChanged if the list is not exactly the organization's fields (someone added or deleted one in the meantime).
pub async fn reorder_sale_fields(
    db: &PgPool,
    caller_id: &UserId,
    organization_id: Uuid,
    field_ids: &[Uuid],
) -> Result<(), SaleError> {
    // 1. The caller must be a member with the edit_organization permission.
    require_organization_permission(db, caller_id, organization_id, OrganizationPermission::EditOrganization).await?;

    // 2. The list must hold every field exactly once.
    let mut transaction = db.begin().await?;

    // Reads the ids of the organization's custom fields and locks those rows until the transaction ends, so none can be
    // deleted before the new order is saved. Changes nothing. Returns one id per field, or an empty Vec.
    // Err(sqlx::Error) if the database call fails.
    let current_ids = sqlx::query_scalar!(
        r#"SELECT "id" FROM "saleField" WHERE "organizationId" = $1 ORDER BY "id" FOR UPDATE"#,
        organization_id
    )
    .fetch_all(&mut *transaction)
    .await?;

    let sent: HashSet<&Uuid> = field_ids.iter().collect();
    let current: HashSet<&Uuid> = current_ids.iter().collect();
    let has_every_field_once = field_ids.len() == current_ids.len() && sent == current;

    if !has_every_field_once {
        return Err(SaleError::FieldsChanged);
    }

    // 3. Save the order.
    // Sets each field's "position" to its place in the list ($2): WITH ORDINALITY numbers the ids 1, 2, 3...
    // Changes one row per field. Returns nothing. Err(sqlx::Error) if the database call fails.
    sqlx::query!(
        r#"
        UPDATE "saleField"
        SET "position" = "newOrder"."place"::integer
        FROM UNNEST($2::uuid[]) WITH ORDINALITY AS "newOrder" ("id", "place")
        WHERE "saleField"."id" = "newOrder"."id" AND "saleField"."organizationId" = $1
        "#,
        organization_id,
        field_ids
    )
    .execute(&mut *transaction)
    .await?;

    transaction.commit().await?;

    Ok(())
}
