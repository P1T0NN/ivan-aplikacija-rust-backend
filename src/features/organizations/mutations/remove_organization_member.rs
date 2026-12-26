use sqlx::PgPool;
use uuid::Uuid;

use crate::features::{
    organizations::{
        helpers::{
            check_leads_a_team::check_leads_a_team,
            check_organization_membership::check_organization_membership,
            require_organization_permission::require_organization_permission,
        },
        organizations_errors::OrganizationError,
        organizations_types::OrganizationPermission,
    },
    user::user_types::UserId,
};

// The caller removes one member (the target) from the organization.
// NotAMember if the caller is not a member, InsufficientRole without remove_members,
// MemberNotFound if the target is not a member,
// OwnershipTransferRequired if the target is the owner (only an ownership transfer changes the owner),
// TeamLeadTransferRequired if the target leads a team here (the team needs a new lead first).
pub async fn remove_organization_member(
    db: &PgPool,
    caller_id: &UserId,
    organization_id: Uuid,
    target_user_id: &UserId
) -> Result<(), OrganizationError> {
    // 1. The caller must be a member with the remove_members permission.
    require_organization_permission(db, caller_id, organization_id, OrganizationPermission::RemoveMembers).await?;

    // 2. The target must be a member. NotAMember here means the *target* is missing, so it becomes
    // MemberNotFound ("member not found"), not "organization not found".
    let target_membership = match check_organization_membership(db, target_user_id, organization_id).await {
        Ok(membership) => membership,
        Err(OrganizationError::NotAMember) => return Err(OrganizationError::MemberNotFound),
        Err(error) => return Err(error),
    };

    // 3. The owner can not be removed, by anyone (including themselves): an organization has exactly one owner,
    // and only an ownership transfer changes who it is. After a transfer the old owner is a normal member
    // and can be removed like any other.
    if target_membership.is_owner {
        return Err(OrganizationError::OwnershipTransferRequired);
    }

    // 4. A team lead can not be removed: each of their teams needs a new lead first.
    let target_leads_a_team = check_leads_a_team(db, target_user_id, organization_id).await?;

    if target_leads_a_team {
        return Err(OrganizationError::TeamLeadTransferRequired);
    }

    // 5. Remove the member.
    // Removes one member from one organization.
    // Finds the member row by its primary key ("organizationId", "userId") and deletes it.
    // Deletes only that one row: the user, the organization and its roles stay as they are.
    // Returns how many rows were deleted: 1 if the member was found, 0 if this user is not a member of this organization.
    let remove_member = sqlx::query!(
        r#"
        DELETE FROM "organizationMember"
        WHERE "organizationId" = $1 AND "userId" = $2
        "#,
        organization_id,
        target_user_id.0
    )
    .execute(db)
    .await;

    match remove_member {
        Ok(row) if row.rows_affected() == 0 => {
            Err(OrganizationError::MemberNotFound)
        }
        Ok(_)  => Ok(()),
        Err(error) => Err(error.into())
    }
}