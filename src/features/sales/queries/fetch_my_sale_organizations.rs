use sqlx::{PgPool, types::Json};

use crate::features::{
    organizations::organizations_types::OrganizationCurrency,
    sales::{
        sales_errors::SaleError,
        sales_types::{SaleField, SaleOrganization, SaleTeam},
    },
    user::user_types::UserId,
};

// Everything the "Record a Sale" page can pick from: the caller's organizations, each with the caller's own teams in it
// and the organization's custom fields.
// One request, so the page can fill in the organization and the team right away.
// No paging: one user is rarely in many organizations.
pub async fn fetch_my_sale_organizations(
    db: &PgPool,
    caller_id: &UserId,
) -> Result<Vec<SaleOrganization>, SaleError> {
    // Reads the organizations the caller is a member of, archived (deleted) ones left out. Changes nothing.
    // For each one, the inner SELECT builds a JSON list [{ "id", "name" }] of the teams the caller is in there,
    // by name. jsonb_agg gives NULL when there are none, and COALESCE turns that into an empty list.
    // The second inner SELECT does the same for the organization's custom fields, in the order they are shown.
    // The organizations and the teams are sorted by name (A to Z, ignoring case), then id, so the order never changes.
    // Returns one SaleOrganization { id, name, currency, teams, fields } per organization, or an empty Vec if there are none.
    // Err(sqlx::Error) if the database call fails.
    // `!` tells sqlx the value is never NULL. `: Json<Vec<SaleTeam>>` decodes the JSON list into Rust structs,
    // `: OrganizationCurrency` decodes the Postgres enum into the Rust one.
    let organizations = sqlx::query_as!(
        SaleOrganization,
        r#"
        SELECT
            "organization"."id" AS "id!",
            "organization"."name" AS "name!",
            "organization"."currency" AS "currency!: OrganizationCurrency",
            COALESCE((
                SELECT jsonb_agg(
                    jsonb_build_object('id', "team"."id", 'name', "team"."name")
                    ORDER BY lower("team"."name"), "team"."id"
                )
                FROM "teamMember"
                JOIN "team" ON "team"."id" = "teamMember"."teamId"
                WHERE "teamMember"."organizationId" = "organization"."id" AND "teamMember"."userId" = $1
            ), '[]'::jsonb) AS "teams!: Json<Vec<SaleTeam>>",
            COALESCE((
                SELECT jsonb_agg(
                    jsonb_build_object(
                        'id', "saleField"."id",
                        'name', "saleField"."name",
                        'type', "saleField"."type",
                        'isOptional', "saleField"."isOptional"
                    )
                    ORDER BY "saleField"."position", "saleField"."id"
                )
                FROM "saleField"
                WHERE "saleField"."organizationId" = "organization"."id"
            ), '[]'::jsonb) AS "fields!: Json<Vec<SaleField>>"
        FROM "organizationMember"
        JOIN "organization" ON "organization"."id" = "organizationMember"."organizationId"
        WHERE "organizationMember"."userId" = $1 AND "organization"."archivedAt" IS NULL
        ORDER BY lower("organization"."name"), "organization"."id"
        "#,
        caller_id.0
    )
    .fetch_all(db)
    .await?;

    Ok(organizations)
}
