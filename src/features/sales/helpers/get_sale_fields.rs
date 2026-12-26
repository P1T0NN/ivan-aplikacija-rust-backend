use sqlx::PgPool;
use uuid::Uuid;

use crate::features::sales::{
    sales_errors::SaleError,
    sales_types::{SaleField, SaleFieldType},
};

// One organization's custom fields, in the order they are shown. Does not check the caller: that is done before.
pub async fn get_sale_fields(db: &PgPool, organization_id: Uuid) -> Result<Vec<SaleField>, SaleError> {
    // Reads every custom field of this organization, sorted by "position", then id. Changes nothing.
    // Returns one SaleField { id, name, field_type, is_optional } per field, or an empty Vec if there are none.
    // Err(sqlx::Error) if the database call fails.
    // `AS "..."` renames each column to the struct's field name so query_as! can match them.
    // `: SaleFieldType` decodes the Postgres enum into the Rust one.
    let fields = sqlx::query_as!(
        SaleField,
        r#"
        SELECT
            "id",
            "name",
            "type" AS "field_type: SaleFieldType",
            "isOptional" AS "is_optional"
        FROM "saleField"
        WHERE "organizationId" = $1
        ORDER BY "position", "id"
        "#,
        organization_id
    )
    .fetch_all(db)
    .await?;

    Ok(fields)
}
