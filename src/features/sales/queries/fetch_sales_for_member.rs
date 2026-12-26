use sqlx::{PgPool, types::Json};
use uuid::Uuid;

use crate::features::{
    organizations::{
        helpers::check_organization_membership::check_organization_membership,
        organizations_errors::OrganizationError, organizations_types::OrganizationPermission,
    },
    sales::{helpers::get_previous_sales_totals::get_previous_sales_totals, sales_errors::SaleError, sales_types::{MemberSaleListItem, MemberSalesFilters, MemberSalesPage, SaleFieldAnswer, SaleTeam}, utils::{check_previous_sales_period::check_previous_sales_period, check_sales_period::check_sales_period}},
    user::user_types::UserId,
};

// The caller reads one page of a member's sales in one organization, how many there are and what they add up to,
// the teams they have sales for, and the member's name. `filters` picks the period, the team and the order (see MemberSalesFilters).
// Everyone may read their own; reading another member's needs the view_member_sales permission (the owner always has it).
// Organization(NotAMember) if the caller is not in the organization (or it is archived),
// Organization(InsufficientRole) if they ask for another member's sales without the permission,
// Organization(MemberNotFound) if the user in the path is not a member of this organization,
// InvalidPeriod if `to` is not after `from`, PeriodTooLong if they are more than 366 days apart,
// and the errors of check_previous_sales_period for the earlier period to compare with.
pub async fn fetch_sales_for_member(
    db: &PgPool,
    caller_id: &UserId,
    organization_id: Uuid,
    member_user_id: &UserId,
    filters: &MemberSalesFilters,
    limit: i64,
    offset: i64,
) -> Result<MemberSalesPage, SaleError> {
    // 1. The caller must be a member, and may read their own sales or have the permission.
    let caller_membership = check_organization_membership(db, caller_id, organization_id).await?;
    let is_caller = member_user_id == caller_id;
    let can_view_member_sales = caller_membership.has_permission(OrganizationPermission::ViewMemberSales);

    if !is_caller && !can_view_member_sales {
        return Err(OrganizationError::InsufficientRole.into());
    }

    // 2. The user in the path must be a member too.
    // Reads the current name of one member of this organization. Changes nothing.
    // Returns Some(name), or None if that user is not a member here. Err(sqlx::Error) if the database call fails.
    let member_name = sqlx::query_scalar!(
        r#"
        SELECT "user"."name"
        FROM "organizationMember"
        JOIN "user" ON "user"."id" = "organizationMember"."userId"
        WHERE "organizationMember"."organizationId" = $1 AND "organizationMember"."userId" = $2
        "#,
        organization_id,
        member_user_id.0
    )
    .fetch_optional(db)
    .await?;

    let Some(member_name) = member_name else {
        return Err(OrganizationError::MemberNotFound.into());
    };

    // 3. The period must be at most 366 days long.
    check_sales_period(filters.from, filters.to)?;
    let previous_period = check_previous_sales_period(filters.previous_from, filters.previous_to)?;

    // 4. Read the sales.
    let can_delete_member_sales = caller_membership.has_permission(OrganizationPermission::DeleteMemberSales);

    // Reads one page of the sales this member recorded in this organization, each with its team's name. Changes nothing.
    // LEFT JOIN keeps sales without a team (the seller was in none, or the team was deleted): their team is NULL.
    // Filters, each skipped when it is NULL: recorded at or after $5, recorded before $6, recorded for the team $7.
    // Order ($8): each CASE line only counts for its own sort word and is NULL (no effect) for the others.
    // Always last: newest first, then id, so every sale lands on exactly one page and ties never move.
    // ('newest' uses only that last part.)
    // "can_delete": true if the caller ($9) recorded the sale, or has the delete_member_sales permission ($10),
    // but always false if the prize for the sale's month was already given out ("saleMonthIsAwarded", see delete_sale).
    // COALESCE makes it FALSE instead of NULL when the seller deleted their account.
    // LIMIT $3 OFFSET $4: skips `offset` sales and returns at most `limit` (from calculate_offset_pagination).
    // Returns one MemberSaleListItem per sale on this page, or an empty Vec past the last page or if none match.
    // Err(sqlx::Error) if the database call fails.
    // `AS "..."` renames each column to the struct's field name so query_as! can match them.
    // `!` tells sqlx the value is never NULL, `?` that it can be.
    // `: Json<Vec<SaleFieldAnswer>>` decodes the saved JSON list of answers into Rust structs.
    let sales = sqlx::query_as!(
        MemberSaleListItem,
        r#"
        SELECT
            "sale"."id" AS "id!",
            "sale"."amount" AS "amount!",
            "team"."id" AS "team_id?",
            "team"."name" AS "team_name?",
            "sale"."fields" AS "fields!: Json<Vec<SaleFieldAnswer>>",
            "sale"."createdAt" AS "created_at!",
            (COALESCE("sale"."userId" = $9, FALSE) OR $10)
                AND NOT "saleMonthIsAwarded"("sale"."teamId", "sale"."createdAt") AS "can_delete!"
        FROM "sale"
        LEFT JOIN "team" ON "team"."id" = "sale"."teamId"
        WHERE "sale"."organizationId" = $1 AND "sale"."userId" = $2
            AND ($5::timestamptz IS NULL OR "sale"."createdAt" >= $5)
            AND ($6::timestamptz IS NULL OR "sale"."createdAt" < $6)
            AND ($7::uuid IS NULL OR "sale"."teamId" = $7)
        ORDER BY
            CASE WHEN $8 = 'oldest' THEN "sale"."createdAt" END ASC,
            CASE WHEN $8 = 'highest_amount' THEN "sale"."amount" END DESC,
            CASE WHEN $8 = 'lowest_amount' THEN "sale"."amount" END ASC,
            "sale"."createdAt" DESC,
            "sale"."id" DESC
        LIMIT $3 OFFSET $4
        "#,
        organization_id,
        member_user_id.0,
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

    // Counts the member's sales that match the same filters (every page, not just this one) and adds up their amounts.
    // Changes nothing. Always returns one row { total, total_amount }, both 0 if none match.
    // Err(sqlx::Error) if the database call fails.
    // SUM gives NULL when there are no rows (COALESCE turns it into 0) and a decimal type otherwise (::bigint makes it i64).
    let totals = sqlx::query!(
        r#"
        SELECT
            COUNT(*) AS "total!",
            COALESCE(SUM("amount"), 0)::bigint AS "total_amount!"
        FROM "sale"
        WHERE "organizationId" = $1 AND "userId" = $2
            AND ($3::timestamptz IS NULL OR "createdAt" >= $3)
            AND ($4::timestamptz IS NULL OR "createdAt" < $4)
            AND ($5::uuid IS NULL OR "teamId" = $5)
        "#,
        organization_id,
        member_user_id.0,
        filters.from,
        filters.to,
        filters.team_id
    )
    .fetch_one(db)
    .await?;

    // Reads every team this member has at least one sale for in this organization, for the app's team filter.
    // Ignores the filters on purpose, so picking one team does not make the others disappear. Changes nothing.
    // Sorted by name (A to Z, ignoring case), then id. Returns one SaleTeam { id, name } per team, or an empty Vec.
    // Err(sqlx::Error) if the database call fails.
    let teams = sqlx::query_as!(
        SaleTeam,
        r#"
        SELECT "team"."id", "team"."name"
        FROM "team"
        WHERE "team"."organizationId" = $1
            AND EXISTS (
                SELECT 1 FROM "sale"
                WHERE "sale"."teamId" = "team"."id" AND "sale"."organizationId" = $1 AND "sale"."userId" = $2
            )
        ORDER BY lower("team"."name"), "team"."id"
        "#,
        organization_id,
        member_user_id.0
    )
    .fetch_all(db)
    .await?;

    // The same totals for the earlier period to compare with, if one was sent.
    let previous_totals =
        get_previous_sales_totals(db, organization_id, Some(member_user_id), filters.team_id, previous_period).await?;

    Ok(MemberSalesPage {
        member_name,
        sales,
        total: totals.total,
        total_amount: totals.total_amount,
        previous_totals,
        teams,
    })
}
