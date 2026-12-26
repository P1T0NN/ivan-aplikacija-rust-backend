use chrono_tz::Tz;
use sqlx::PgPool;
use uuid::Uuid;

use crate::features::{
    organizations::{
        helpers::check_organization_membership::check_organization_membership,
        organizations_errors::OrganizationError, organizations_types::OrganizationPermission,
    },
    sales::{
        sales_errors::SaleError,
        sales_types::{DailySalesTotal, DailySalesTotalsFilters},
        utils::check_sales_period::check_sales_period,
    },
    user::user_types::UserId,
};

// The caller reads how much was sold on each day of a period, for a chart: the whole organization's sales, or one
// member's if `filters.user_id` is set. Days without sales are left out.
// Everyone may read their own; everyone's or another member's need the view_member_sales permission
// (the owner always has it), the same as in fetch_sales_for_organization and fetch_sales_for_member.
// Organization(NotAMember) if the caller is not in the organization (or it is archived),
// Organization(InsufficientRole) if they ask for more than their own sales without the permission,
// Organization(MemberNotFound) if the user in the filter is not a member of this organization,
// InvalidPeriod if `to` is not after `from`, PeriodTooLong if they are more than 366 days apart,
// InvalidTimeZone if the time zone's name is unknown.
pub async fn fetch_daily_sales_totals(
    db: &PgPool,
    caller_id: &UserId,
    organization_id: Uuid,
    filters: &DailySalesTotalsFilters,
) -> Result<Vec<DailySalesTotal>, SaleError> {
    // 1. The caller must be a member, and ask for only their own sales or have the permission.
    let caller_membership = check_organization_membership(db, caller_id, organization_id).await?;
    let is_own_sales = filters.user_id.as_ref() == Some(caller_id);
    let can_view_member_sales = caller_membership.has_permission(OrganizationPermission::ViewMemberSales);

    if !is_own_sales && !can_view_member_sales {
        return Err(OrganizationError::InsufficientRole.into());
    }

    // 2. Another user must be a member too. NotAMember here means *they* are missing, so it becomes
    // MemberNotFound ("member not found"), not "organization not found".
    if let Some(member_user_id) = &filters.user_id && !is_own_sales
    {
        match check_organization_membership(db, member_user_id, organization_id).await {
            Ok(_) => {}
            Err(OrganizationError::NotAMember) => return Err(OrganizationError::MemberNotFound.into()),
            Err(error) => return Err(error.into()),
        }
    }

    // 3. The period must be at most 366 days long, and the time zone must exist.
    check_sales_period(Some(filters.from), Some(filters.to))?;

    let Ok(time_zone) = filters.time_zone.parse::<Tz>() else {
        return Err(SaleError::InvalidTimeZone);
    };

    // 4. Add up the sales of each day.
    // Groups the sales recorded at or after $2 and before $3 by day, and counts and adds up each day. Changes nothing.
    // $5 keeps only one member's sales; NULL means everyone's.
    // `AT TIME ZONE $4` gives the date and time a clock in that time zone showed when the sale was recorded, and
    // `::date` keeps the date: 23:30 in UTC is already the next day in Belgrade.
    // The period is compared with "createdAt" itself, so the indexes on it can be used.
    // GROUP BY 1 and ORDER BY 1 mean the first column, the day: one row per day, oldest first.
    // SUM of BIGINT is a decimal type, and ::bigint makes it i64.
    // Returns one DailySalesTotal { day, total, total_amount } per day that has sales, or an empty Vec if there are none.
    // Err(sqlx::Error) if the database call fails.
    let days = sqlx::query_as!(
        DailySalesTotal,
        r#"
        SELECT
            ("createdAt" AT TIME ZONE $4::text)::date AS "day!",
            COUNT(*) AS "total!",
            SUM("amount")::bigint AS "total_amount!"
        FROM "sale"
        WHERE "organizationId" = $1
            AND "createdAt" >= $2
            AND "createdAt" < $3
            AND ($5::text IS NULL OR "userId" = $5)
        GROUP BY 1
        ORDER BY 1
        "#,
        organization_id,
        filters.from,
        filters.to,
        time_zone.name(),
        filters.user_id.as_ref().map(|user_id| user_id.0.as_str())
    )
    .fetch_all(db)
    .await;

    match days {
        Ok(days) => Ok(days),
        // 22023 (invalid parameter value): Postgres has its own list of time zones, and this one is not on it.
        Err(sqlx::Error::Database(error)) if error.code().as_deref() == Some("22023") => {
            Err(SaleError::InvalidTimeZone)
        }
        Err(error) => Err(error.into()),
    }
}
