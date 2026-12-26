use sqlx::{PgPool, types::Json};
use uuid::Uuid;

use crate::features::{
    organizations::{
        helpers::require_organization_permission::require_organization_permission,
        organizations_errors::OrganizationError, organizations_types::OrganizationPermission,
    },
    sales::{
        helpers::get_previous_sales_totals::get_previous_sales_totals,
        sales_errors::SaleError,
        sales_types::{
            OrganizationSaleListItem, OrganizationSalesFilters, OrganizationSalesPage, SaleFieldAnswer, SaleTeam,
        },
        utils::{
            check_previous_sales_period::check_previous_sales_period, check_sales_period::check_sales_period,
        },
    },
    user::user_types::UserId,
};

// The caller reads one page of every sale recorded in the organization, how many there are and what they add up to,
// the teams that have sales, and the organization's name.
// `filters` picks the period, the team and the order (see OrganizationSalesFilters).
// Sales of people who left the organization or deleted their account are included.
// Allowed for anyone with the view_member_sales permission (the owner always has it).
// Organization(NotAMember) if the caller is not in the organization (or it is archived),
// Organization(InsufficientRole) without the permission,
// InvalidPeriod if `to` is not after `from`, PeriodTooLong if they are more than 366 days apart,
// and the errors of check_previous_sales_period for the earlier period to compare with.
pub async fn fetch_sales_for_organization(
    db: &PgPool,
    caller_id: &UserId,
    organization_id: Uuid,
    filters: &OrganizationSalesFilters,
    limit: i64,
    offset: i64,
) -> Result<OrganizationSalesPage, SaleError> {
    // 1. The caller must be a member with the view_member_sales permission.
    let caller_membership =
        require_organization_permission(db, caller_id, organization_id, OrganizationPermission::ViewMemberSales).await?;

    // 2. The period must be at most 366 days long.
    check_sales_period(filters.from, filters.to)?;
    let previous_period = check_previous_sales_period(filters.previous_from, filters.previous_to)?;

    // 3. Read the sales.
    let can_delete_member_sales = caller_membership.has_permission(OrganizationPermission::DeleteMemberSales);

    // Reads one page of the sales recorded in this organization, each with its seller and its team. Changes nothing.
    // The first LEFT JOIN keeps sales whose seller deleted their account: their id and picture are NULL, and COALESCE
    // falls back to the name saved with the sale. Everyone else is shown with their current name.
    // The second LEFT JOIN keeps sales without a team (the seller was in none, or the team was deleted): it is NULL.
    // Filters, each skipped when it is NULL: recorded at or after $4, recorded before $5, recorded for the team $6.
    // Order ($7): each CASE line only counts for its own sort word and is NULL (no effect) for the others.
    // Always last: newest first, then id, so every sale lands on exactly one page and ties never move.
    // ('newest' uses only that last part.)
    // "can_delete": true if the caller ($8) recorded the sale, or has the delete_member_sales permission ($9),
    // but always false if the prize for the sale's month was already given out ("saleMonthIsAwarded", see delete_sale).
    // COALESCE makes it FALSE instead of NULL when the seller deleted their account.
    // LIMIT $2 OFFSET $3: skips `offset` sales and returns at most `limit` (from calculate_offset_pagination).
    // Returns one OrganizationSaleListItem per sale on this page, or an empty Vec past the last page or if none match.
    // Err(sqlx::Error) if the database call fails.
    // `AS "..."` renames each column to the struct's field name so query_as! can match them.
    // `!` tells sqlx the value is never NULL, `?` that it can be. `: UserId` decodes the text id into the UserId wrapper.
    // `: Json<Vec<SaleFieldAnswer>>` decodes the saved JSON list of answers into Rust structs.
    let sales = sqlx::query_as!(
        OrganizationSaleListItem,
        r#"
        SELECT
            "sale"."id" AS "id!",
            "sale"."amount" AS "amount!",
            "user"."id" AS "seller_id?: UserId",
            COALESCE("user"."name", "sale"."name") AS "seller_name!",
            "user"."image" AS "seller_image?",
            "team"."id" AS "team_id?",
            "team"."name" AS "team_name?",
            "sale"."fields" AS "fields!: Json<Vec<SaleFieldAnswer>>",
            "sale"."createdAt" AS "created_at!",
            (COALESCE("sale"."userId" = $8, FALSE) OR $9)
                AND NOT "saleMonthIsAwarded"("sale"."teamId", "sale"."createdAt") AS "can_delete!"
        FROM "sale"
        LEFT JOIN "user" ON "user"."id" = "sale"."userId"
        LEFT JOIN "team" ON "team"."id" = "sale"."teamId"
        WHERE "sale"."organizationId" = $1
            AND ($4::timestamptz IS NULL OR "sale"."createdAt" >= $4)
            AND ($5::timestamptz IS NULL OR "sale"."createdAt" < $5)
            AND ($6::uuid IS NULL OR "sale"."teamId" = $6)
        ORDER BY
            CASE WHEN $7 = 'oldest' THEN "sale"."createdAt" END ASC,
            CASE WHEN $7 = 'highest_amount' THEN "sale"."amount" END DESC,
            CASE WHEN $7 = 'lowest_amount' THEN "sale"."amount" END ASC,
            "sale"."createdAt" DESC,
            "sale"."id" DESC
        LIMIT $2 OFFSET $3
        "#,
        organization_id,
        limit,
        offset,
        filters.from,
        filters.to,
        filters.team_id,
        filters.sort.as_sql_word(),
        caller_id.0,
        can_delete_member_sales
    )
    .fetch_all(db)
    .await?;

    // Counts the organization's sales that match the same filters (every page, not just this one) and adds up their
    // amounts. Also reads the organization's current name, here because this query always returns exactly one row.
    // Changes nothing. Returns { total, total_amount, organization_name }: both numbers are 0 if no sale matches, and the
    // name is None only if the organization was deleted after step 1.
    // Err(sqlx::Error) if the database call fails.
    // SUM gives NULL when there are no rows (COALESCE turns it into 0) and a decimal type otherwise (::bigint makes it i64).
    let totals = sqlx::query!(
        r#"
        SELECT
            COUNT(*) AS "total!",
            COALESCE(SUM("amount"), 0)::bigint AS "total_amount!",
            (SELECT "name" FROM "organization" WHERE "id" = $1) AS "organization_name"
        FROM "sale"
        WHERE "organizationId" = $1
            AND ($2::timestamptz IS NULL OR "createdAt" >= $2)
            AND ($3::timestamptz IS NULL OR "createdAt" < $3)
            AND ($4::uuid IS NULL OR "teamId" = $4)
        "#,
        organization_id,
        filters.from,
        filters.to,
        filters.team_id
    )
    .fetch_one(db)
    .await?;

    let Some(organization_name) = totals.organization_name else {
        return Err(OrganizationError::NotAMember.into());
    };

    // Reads every team of this organization that has at least one sale, for the app's team filter.
    // Ignores the filters on purpose, so picking one team does not make the others disappear. Changes nothing.
    // Sorted by name (A to Z, ignoring case), then id. Returns one SaleTeam { id, name } per team, or an empty Vec.
    // Err(sqlx::Error) if the database call fails.
    let teams = sqlx::query_as!(
        SaleTeam,
        r#"
        SELECT "team"."id", "team"."name"
        FROM "team"
        WHERE "team"."organizationId" = $1
            AND EXISTS (SELECT 1 FROM "sale" WHERE "sale"."teamId" = "team"."id")
        ORDER BY lower("team"."name"), "team"."id"
        "#,
        organization_id
    )
    .fetch_all(db)
    .await?;

    // The same totals for the earlier period to compare with, if one was sent.
    let previous_totals =
        get_previous_sales_totals(db, organization_id, None, filters.team_id, previous_period).await?;

    Ok(OrganizationSalesPage {
        organization_name,
        sales,
        total: totals.total,
        total_amount: totals.total_amount,
        previous_totals,
        teams,
    })
}
