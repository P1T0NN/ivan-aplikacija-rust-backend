use sqlx::PgPool;
use uuid::Uuid;

use crate::features::{
    sales::{
        sales_errors::SaleError,
        sales_types::{SalesPeriod, SalesTotals},
    },
    user::user_types::UserId,
};

// How many sales an earlier period has and what they add up to, for the comparison in the three sales lists.
// `period` comes from check_previous_sales_period. None (nothing to compare with) gives None without asking the database.
// `member_user_id` and `team_id` are the same filters as the list's own total: None means everyone, or every team.
// Does not check the caller: that is done before.
pub async fn get_previous_sales_totals(
    db: &PgPool,
    organization_id: Uuid,
    member_user_id: Option<&UserId>,
    team_id: Option<Uuid>,
    period: Option<SalesPeriod>,
) -> Result<Option<SalesTotals>, SaleError> {
    let Some(period) = period else {
        return Ok(None);
    };

    // Counts this organization's sales recorded at or after $2 and before $3, and adds up their amounts.
    // $4 keeps only one member's sales and $5 only one team's, each skipped when it is NULL. Changes nothing.
    // Always returns one SalesTotals { total, total_amount }, both 0 if none match.
    // Err(sqlx::Error) if the database call fails.
    // SUM gives NULL when there are no rows (COALESCE turns it into 0) and a decimal type otherwise (::bigint makes it i64).
    let totals = sqlx::query_as!(
        SalesTotals,
        r#"
        SELECT
            COUNT(*) AS "total!",
            COALESCE(SUM("amount"), 0)::bigint AS "total_amount!"
        FROM "sale"
        WHERE "organizationId" = $1
            AND "createdAt" >= $2
            AND "createdAt" < $3
            AND ($4::text IS NULL OR "userId" = $4)
            AND ($5::uuid IS NULL OR "teamId" = $5)
        "#,
        organization_id,
        period.from,
        period.to,
        member_user_id.map(|user_id| user_id.0.as_str()),
        team_id
    )
    .fetch_one(db)
    .await?;

    Ok(Some(totals))
}
