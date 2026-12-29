use sqlx::PgPool;
use uuid::Uuid;

use crate::features::{
    organizations::{
        helpers::{
            check_leads_a_team::check_leads_a_team,
            check_organization_membership_even_if_locked::check_organization_membership_even_if_locked,
            give_teams_to_owner::give_teams_to_owner,
        },
        organizations_errors::OrganizationError,
    },
    subscriptions::helpers::check_organization_locked::check_organization_locked,
    user::user_types::UserId,
};

// The caller leaves the organization on their own. No permission needed: any member may leave,
// except the owner and team leads.
// NotAMember if the caller is not a member (or the organization is archived),
// OwnershipTransferRequired if the caller is the owner: an organization has exactly one owner,
// so the owner must transfer ownership first (or delete the organization).
// TeamLeadTransferRequired if the caller leads a team here: they must hand it to another team member first.
// Also works while the organization is locked because it isn't paid for. Nobody can pick a new lead then, so the teams the
// caller leads go to the owner instead.
// `payments_enabled` is SUBSCRIPTION_PAYMENTS_ENABLED, passed in so the tests can check both.
pub async fn leave_organization(
    db: &PgPool,
    caller_id: &UserId,
    organization_id: Uuid,
    payments_enabled: bool,
) -> Result<(), OrganizationError> {
    // 1. The caller must be a member, and not the owner.
    let caller_membership = check_organization_membership_even_if_locked(db, caller_id, organization_id).await?;

    if caller_membership.is_owner {
        return Err(OrganizationError::OwnershipTransferRequired);
    }

    // 2. The caller must not lead a team here: each of their teams needs a new lead first.
    let is_locked = check_organization_locked(db, organization_id, payments_enabled).await?;

    if !is_locked {
        let leads_a_team = check_leads_a_team(db, caller_id, organization_id).await?;

        if leads_a_team {
            return Err(OrganizationError::TeamLeadTransferRequired);
        }
    }

    // 3. Leave. In one transaction, so the teams only change hands if the caller really leaves.
    let mut transaction = db.begin().await?;

    if is_locked {
        give_teams_to_owner(&mut transaction, caller_id, &[organization_id]).await?;
    }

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
    .execute(&mut *transaction)
    .await?;

    if leave.rows_affected() == 0 {
        return Err(OrganizationError::NotAMember);
    }

    // Fails with "teamLeadIdFkey" (OrganizationError::TeamLeadTransferRequired) if the caller became a lead after step 2.
    transaction.commit().await?;

    Ok(())
}
