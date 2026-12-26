use sqlx::PgPool;
use uuid::Uuid;

use crate::features::{
    organizations::{
        helpers::{
            check_leads_a_team::check_leads_a_team,
            check_organization_membership::check_organization_membership,
        },
        organizations_errors::OrganizationError,
    },
    user::user_types::UserId,
};

// The caller leaves the organization on their own. No permission needed: any member may leave,
// except the owner and team leads.
// NotAMember if the caller is not a member (or the organization is archived),
// OwnershipTransferRequired if the caller is the owner: an organization has exactly one owner,
// so the owner must transfer ownership first (or delete the organization).
// TeamLeadTransferRequired if the caller leads a team here: they must hand it to another team member first.
pub async fn leave_organization(
    db: &PgPool,
    caller_id: &UserId,
    organization_id: Uuid,
) -> Result<(), OrganizationError> {
    // 1. The caller must be a member, and not the owner.
    let caller_membership = check_organization_membership(db, caller_id, organization_id).await?;

    if caller_membership.is_owner {
        return Err(OrganizationError::OwnershipTransferRequired);
    }

    // 2. The caller must not lead a team here: each of their teams needs a new lead first.
    let leads_a_team = check_leads_a_team(db, caller_id, organization_id).await?;

    if leads_a_team {
        return Err(OrganizationError::TeamLeadTransferRequired);
    }

    // 3. Leave.
    // Removes the caller's member row from this organization, found by its primary key ("organizationId", "userId").
    // Deletes only that one row: the user, the organization and its roles stay as they are.
    // Returns how many rows were deleted: 1 if the caller left, 0 if they were removed in the meantime.
    let leave = sqlx::query!(
        r#"
        DELETE FROM "organizationMember"
        WHERE "organizationId" = $1 AND "userId" = $2
        "#,
        organization_id,
        caller_id.0
    )
    .execute(db)
    .await?;

    if leave.rows_affected() == 0 {
        return Err(OrganizationError::NotAMember);
    }

    Ok(())
}
