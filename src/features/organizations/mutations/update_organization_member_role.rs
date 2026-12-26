use sqlx::PgPool;
use uuid::Uuid;

use crate::features::{
    organizations::{
        helpers::{
            check_organization_membership::check_organization_membership,
            require_organization_permission::require_organization_permission,
        },
        organizations_errors::OrganizationError,
        organizations_types::OrganizationPermission,
        queries::fetch_organization_role_is_owner::fetch_organization_role_is_owner,
    },
    user::user_types::UserId,
};

// The caller moves one member (the target) of the organization to another role of the same organization.
// NotAMember if the caller is not a member, InsufficientRole without change_member_roles,
// MemberNotFound if the target is not a member, RoleNotFound if the role is not one of this organization's,
// OwnershipTransferRequired if the change involves the owner role: an organization has exactly one owner, and only an
// ownership transfer can change who it is (the owner role can't be given, and the owner can't be moved).
pub async fn update_organization_member_role(
    db: &PgPool,
    caller_id: &UserId,
    organization_id: Uuid,
    target_user_id: &UserId,
    role_id: Uuid
) -> Result<(), OrganizationError> {
    // 1. The caller must be a member with the change_member_roles permission.
    // "?" goes at the end here because we just simply return in Ok the value and in err we do error.into()
    // (here the error is already an OrganizationError, the type this function returns, so .into() changes nothing)
    require_organization_permission(db, caller_id, organization_id, OrganizationPermission::ChangeMemberRoles).await?;

    // 2. The target must be a member. NotAMember here means the *target* is missing, so it becomes
    // MemberNotFound ("member not found"), not "organization not found".
    let target_membership = match check_organization_membership(db, target_user_id, organization_id).await {
        Ok(membership) => membership,
        Err(OrganizationError::NotAMember) => return Err(OrganizationError::MemberNotFound),
        Err(error) => return Err(error),
    };

    // 3. The new role must be one of this organization's roles. Also tells us if it is the owner role.
    let new_role_is_owner = fetch_organization_role_is_owner(db, organization_id, role_id).await?;

    // 4. The owner role is never given or taken here: an organization has exactly one owner,
    // and only an ownership transfer changes who it is. This blocks giving someone the owner role
    // (including the caller giving it to themselves) and moving the owner to another role.
    let touches_owner_role = target_membership.is_owner || new_role_is_owner;
    if touches_owner_role {
        return Err(OrganizationError::OwnershipTransferRequired);
    }

    // 5. Change the role.
    // Moves one member of one organization to a new role.
    // Finds the member row by its primary key ("organizationId", "userId") and sets its "roleId" to the new role.
    // Changes only that one row. Returns how many rows were updated:
    // 1 if the member was found, 0 if this user is not a member of this organization.
    // If the new role does not exist, or belongs to a different organization, the database refuses the update
    // with the "organizationMemberRoleIdFkey" constraint, which `From<sqlx::Error>` turns into `RoleNotFound`.
    let update_member_role = sqlx::query!(
        r#"
        UPDATE "organizationMember"
        SET "roleId" = $3
        WHERE "organizationId" = $1 AND "userId" = $2
        "#,
        organization_id,
        target_user_id.0,
        role_id
    )
    .execute(db)
    .await;

    if let Err(error) = update_member_role {
        return Err(error.into())
    }

    Ok(())
}