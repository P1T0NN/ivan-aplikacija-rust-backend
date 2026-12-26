use sqlx::PgPool;
use uuid::Uuid;

use crate::features::{
    organizations::{
        helpers::require_organization_permission::require_organization_permission,
        organizations_errors::OrganizationError,
        organizations_types::{OrganizationMemberDetails, OrganizationPermission},
    },
    user::user_types::UserId,
};

// The caller reads one member of the organization: the member's profile and role (the same fields as one
// item of the members list), plus what the caller may do to them (the `can_...` flags). Opened when the caller taps a member on the Members page.
// NotAMember if the caller is not a member (outsiders can't tell the organization exists),
// InsufficientRole if they are a member without view_members (owners have every permission),
// MemberNotFound if the user in the path is not a member of this organization.
pub async fn fetch_organization_member(
    db: &PgPool,
    caller_id: &UserId,
    organization_id: Uuid,
    member_user_id: &UserId,
) -> Result<OrganizationMemberDetails, OrganizationError> {
    // 1. The caller must be a member with the view_members permission. Their membership also decides the flags in step 3.
    let caller_membership = require_organization_permission(db, caller_id, organization_id, OrganizationPermission::ViewMembers).await?;

    // 2. Read the member.
    // Reads one member of an organization, with the member's profile and role. Changes nothing.
    // Finds the member row by the primary key of "organizationMember" ("organizationId", "userId"),
    // then the member's user and role by their primary keys.
    // Returns Ok(Some({ user_id, name, email, image, role_id, role_name, is_owner, joined_at })),
    // or Ok(None) if that user is not a member of this organization.
    // Err(sqlx::Error) if the database call fails.
    // `AS "..."` names each field of the returned row.
    // `!` tells sqlx the column is never NULL (it can't always prove that across a JOIN). "image" has no `!`:
    // a user may have no image, so it stays Option<String>. `: UserId` decodes the text id into the UserId wrapper.
    let member = match sqlx::query!(
        r#"
        SELECT
            "user"."id" AS "user_id!: UserId",
            "user"."name" AS "name!",
            "user"."email" AS "email!",
            "user"."image" AS "image",
            "organizationRole"."id" AS "role_id!",
            "organizationRole"."name" AS "role_name!",
            "organizationRole"."isOwner" AS "is_owner!",
            "organizationMember"."createdAt" AS "joined_at!"
        FROM "organizationMember"
        JOIN "user" ON "user"."id" = "organizationMember"."userId"
        JOIN "organizationRole" ON "organizationRole"."id" = "organizationMember"."roleId"
        WHERE "organizationMember"."organizationId" = $1
            AND "organizationMember"."userId" = $2
        "#,
        organization_id,
        member_user_id.0
    )
    .fetch_optional(db)
    .await
    {
        Ok(member) => member,
        Err(error) => return Err(error.into()),
    };

    let member = match member {
        Some(member) => member,
        None => return Err(OrganizationError::MemberNotFound),
    };

    // 3. What the caller may do to this member. The flags only decide which buttons the app shows: each action
    // still does its own checks.
    // Leading a team does not turn off can_remove or can_leave: the button stays visible, and the action answers
    // 409 (TeamLeadTransferRequired), which tells the user to pick a new lead first.
    let is_caller = member.user_id == *caller_id;
    let can_change_role = caller_membership.has_permission(OrganizationPermission::ChangeMemberRoles) && !member.is_owner;
    let can_transfer_ownership = caller_membership.is_owner && !is_caller;
    let can_remove = caller_membership.has_permission(OrganizationPermission::RemoveMembers) && !member.is_owner && !is_caller;
    let can_leave = is_caller && !member.is_owner;
    let can_view_sales = is_caller || caller_membership.has_permission(OrganizationPermission::ViewMemberSales);

    Ok(OrganizationMemberDetails {
        user_id: member.user_id,
        name: member.name,
        email: member.email,
        image: member.image,
        role_id: member.role_id,
        role_name: member.role_name,
        is_owner: member.is_owner,
        joined_at: member.joined_at,
        can_change_role,
        can_transfer_ownership,
        can_remove,
        can_leave,
        can_view_sales,
    })
}
