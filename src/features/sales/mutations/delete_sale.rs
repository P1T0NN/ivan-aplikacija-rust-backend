use sqlx::PgPool;
use uuid::Uuid;

use crate::features::{
    audit_logs::mutations::record_audit_event::record_audit_event,
    background_queue::{background_queue_types::BackgroundQueue, utils::fire_and_forget::fire_and_forget},
    organizations::{
        helpers::check_organization_membership::check_organization_membership,
        organizations_errors::OrganizationError, organizations_types::OrganizationPermission,
    },
    sales::sales_errors::SaleError,
    user::user_types::UserId,
};

// The caller deletes a sale for good. The totals of the sales lists are added up when they are read, so they are right
// without changing anything else.
// Everyone may delete the sales they recorded; other sales need the delete_member_sales permission
// (the owner always has it). The sales lists say the same on each sale as `can_delete`.
// Organization(NotAMember) if the caller is not in the organization (or it is archived),
// SaleNotFound if the sale is not one of this organization's,
// Organization(InsufficientRole) if someone else recorded it and the caller lacks the permission,
// MonthAwarded if it counted for a month whose leaderboard prize was already given out: nobody may delete it then,
// because the ranking of that month already has its winners.
pub async fn delete_sale(
    db: &PgPool,
    background_queue: BackgroundQueue,
    caller_id: &UserId,
    organization_id: Uuid,
    sale_id: Uuid,
) -> Result<(), SaleError> {
    // 1. The caller must be a member of the organization.
    let caller_membership = check_organization_membership(db, caller_id, organization_id).await?;

    // 2. The sale must be the caller's own, or they need the permission.
    // Reads who recorded one sale of this organization, and if the prize for its month was already given out (the
    // database function "saleMonthIsAwarded"). Changes nothing.
    // Returns Some({ seller_id, is_month_awarded }) if the sale exists here, None if not. `seller_id` is None if that account was deleted.
    // Err(sqlx::Error) if the database call fails.
    // `: UserId` decodes the text id into the UserId wrapper.
    let sale = sqlx::query!(
        r#"
        SELECT
            "userId" AS "seller_id: UserId",
            "saleMonthIsAwarded"("teamId", "createdAt") AS "is_month_awarded!"
        FROM "sale"
        WHERE "id" = $1 AND "organizationId" = $2
        "#,
        sale_id,
        organization_id
    )
    .fetch_optional(db)
    .await?;

    let Some(sale) = sale else {
        return Err(SaleError::SaleNotFound);
    };

    let is_own_sale = sale.seller_id.as_ref() == Some(caller_id);
    let can_delete_member_sales = caller_membership.has_permission(OrganizationPermission::DeleteMemberSales);

    if !is_own_sale && !can_delete_member_sales {
        return Err(OrganizationError::InsufficientRole.into());
    }

    // 3. The prize for the sale's month must not be given out yet.
    if sale.is_month_awarded {
        return Err(SaleError::MonthAwarded);
    }

    // 4. Delete the sale.
    // Deletes one row of "sale". Returns how many rows were deleted: 1, or 0 if someone else deleted it after step 2.
    // Err(sqlx::Error) if the database call fails.
    let delete = sqlx::query!(
        r#"
        DELETE FROM "sale"
        WHERE "id" = $1 AND "organizationId" = $2
        "#,
        sale_id,
        organization_id
    )
    .execute(db)
    .await?;

    if delete.rows_affected() == 0 {
        return Err(SaleError::SaleNotFound);
    }

    // 5. Record who deleted the sale, on the background queue (best effort, see AuditLogsSystemDesign.md).
    let audit_task = record_audit_event(
        db,
        caller_id.clone(),
        "sale.deleted".to_string(),
        "sale".to_string(),
        sale_id.to_string(),
    );
    fire_and_forget(background_queue, audit_task);

    Ok(())
}
