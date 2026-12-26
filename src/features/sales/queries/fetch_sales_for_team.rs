use sqlx::{PgPool, types::Json};
use uuid::Uuid;

use crate::features::{
    organizations::{
        helpers::check_organization_membership::check_organization_membership,
        organizations_errors::OrganizationError, organizations_types::OrganizationPermission,
    },
    sales::{
        helpers::get_previous_sales_totals::get_previous_sales_totals,
        sales_errors::SaleError,
        sales_types::{SaleFieldAnswer, TeamSaleListItem, TeamSalesFilters, TeamSalesPage},
        utils::{
            can_view_team_sales::can_view_team_sales, check_previous_sales_period::check_previous_sales_period,
            check_sales_period::check_sales_period,
        },
    },
    teams::{helpers::require_team_visible::require_team_visible, teams_errors::TeamError},
    user::user_types::UserId,
};

// The caller reads one page of the sales recorded for a team, how many there are and what they add up to,
// and the team's name.
// `filters` picks the period and the order (see TeamSalesFilters).
// A sale belongs to the team it was recorded for, so sales of people who left the team since are included.
// Allowed for the team's lead and anyone with the view_member_sales permission (the owner always has it).
// Organization(NotAMember) if the caller is not in the organization (or it is archived),
// Team(NotFound) if the team is not in this organization or the caller may not see it,
// Organization(InsufficientRole) if they may see the team, but not its sales,
// InvalidPeriod if `to` is not after `from`, PeriodTooLong if they are more than 366 days apart,
// and the errors of check_previous_sales_period for the earlier period to compare with.
pub async fn fetch_sales_for_team(
    db: &PgPool,
    caller_id: &UserId,
    organization_id: Uuid,
    team_id: Uuid,
    filters: &TeamSalesFilters,
    limit: i64,
    offset: i64,
) -> Result<TeamSalesPage, SaleError> {
    // 1. The caller must be a member, see the team, and be allowed to see its sales.
    let caller_membership = check_organization_membership(db, caller_id, organization_id).await?;
    
    require_team_visible(db, caller_id, &caller_membership, team_id).await?;

    // Reads the team's current name and its lead's user id. Changes nothing.
    // Returns Some({ name, lead_id }), or None if this organization has no team with this id.
    // Err(sqlx::Error) if the database call fails.
    // `: UserId` decodes the text id into the UserId wrapper.
    let team = sqlx::query!(
        r#"
        SELECT "name", "leadId" AS "lead_id: UserId" FROM "team"
        WHERE "id" = $1 AND "organizationId" = $2
        "#,
        team_id,
        organization_id
    )
    .fetch_optional(db)
    .await?;

    let Some(team) = team else {
        return Err(TeamError::NotFound.into());
    };

    if !can_view_team_sales(&caller_membership, &team.lead_id, caller_id) {
        return Err(OrganizationError::InsufficientRole.into());
    }

    // 2. The period must be at most 366 days long.
    check_sales_period(filters.from, filters.to)?;
    let previous_period = check_previous_sales_period(filters.previous_from, filters.previous_to)?;

    // 3. Read the sales.
    let can_delete_member_sales = caller_membership.has_permission(OrganizationPermission::DeleteMemberSales);

    // Reads one page of the sales recorded for this team, each with its seller. Changes nothing.
    // LEFT JOIN keeps sales whose seller deleted their account: their id and picture are NULL, and COALESCE falls back
    // to the name saved with the sale. Everyone else is shown with their current name.
    // Filters, each skipped when it is NULL: recorded at or after $4, recorded before $5.
    // Order ($6): each CASE line only counts for its own sort word and is NULL (no effect) for the others.
    // Always last: newest first, then id, so every sale lands on exactly one page and ties never move.
    // ('newest' uses only that last part.)
    // "can_delete": true if the caller ($7) recorded the sale, or has the delete_member_sales permission ($8),
    // but always false if the prize for the sale's month was already given out ("saleMonthIsAwarded", see delete_sale).
    // COALESCE makes it FALSE instead of NULL when the seller deleted their account.
    // LIMIT $2 OFFSET $3: skips `offset` sales and returns at most `limit` (from calculate_offset_pagination).
    // Returns one TeamSaleListItem per sale on this page, or an empty Vec past the last page or if none match.
    // Err(sqlx::Error) if the database call fails.
    // `AS "..."` renames each column to the struct's field name so query_as! can match them.
    // `!` tells sqlx the value is never NULL, `?` that it can be. `: UserId` decodes the text id into the UserId wrapper.
    // `: Json<Vec<SaleFieldAnswer>>` decodes the saved JSON list of answers into Rust structs.
    let sales = sqlx::query_as!(
        TeamSaleListItem,
        r#"
        SELECT
            "sale"."id" AS "id!",
            "sale"."amount" AS "amount!",
            "user"."id" AS "seller_id?: UserId",
            COALESCE("user"."name", "sale"."name") AS "seller_name!",
            "user"."image" AS "seller_image?",
            "sale"."fields" AS "fields!: Json<Vec<SaleFieldAnswer>>",
            "sale"."createdAt" AS "created_at!",
            (COALESCE("sale"."userId" = $7, FALSE) OR $8)
                AND NOT "saleMonthIsAwarded"("sale"."teamId", "sale"."createdAt") AS "can_delete!"
        FROM "sale"
        LEFT JOIN "user" ON "user"."id" = "sale"."userId"
        WHERE "sale"."teamId" = $1
            AND ($4::timestamptz IS NULL OR "sale"."createdAt" >= $4)
            AND ($5::timestamptz IS NULL OR "sale"."createdAt" < $5)
        ORDER BY
            CASE WHEN $6 = 'oldest' THEN "sale"."createdAt" END ASC,
            CASE WHEN $6 = 'highest_amount' THEN "sale"."amount" END DESC,
            CASE WHEN $6 = 'lowest_amount' THEN "sale"."amount" END ASC,
            "sale"."createdAt" DESC,
            "sale"."id" DESC
        LIMIT $2 OFFSET $3
        "#,
        team_id,
        limit,
        offset,
        filters.from,
        filters.to,
        filters.sort.as_sql_word(),
        caller_id.0,
        can_delete_member_sales
    )
    .fetch_all(db)
    .await?;

    // Counts the team's sales that match the same filters (every page, not just this one) and adds up their amounts.
    // Changes nothing. Always returns one row { total, total_amount }, both 0 if none match.
    // Err(sqlx::Error) if the database call fails.
    // SUM gives NULL when there are no rows (COALESCE turns it into 0) and a decimal type otherwise (::bigint makes it i64).
    let totals = sqlx::query!(
        r#"
        SELECT
            COUNT(*) AS "total!",
            COALESCE(SUM("amount"), 0)::bigint AS "total_amount!"
        FROM "sale"
        WHERE "teamId" = $1
            AND ($2::timestamptz IS NULL OR "createdAt" >= $2)
            AND ($3::timestamptz IS NULL OR "createdAt" < $3)
        "#,
        team_id,
        filters.from,
        filters.to
    )
    .fetch_one(db)
    .await?;

    // The same totals for the earlier period to compare with, if one was sent.
    let previous_totals = get_previous_sales_totals(db, organization_id, None, Some(team_id), previous_period).await?;

    Ok(TeamSalesPage {
        team_name: team.name,
        sales,
        total: totals.total,
        total_amount: totals.total_amount,
        previous_totals,
    })
}
