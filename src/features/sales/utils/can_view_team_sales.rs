use crate::features::{
    organizations::organizations_types::{OrganizationMembership, OrganizationPermission},
    teams::utils::is_team_lead_or_owner::is_team_lead_or_owner,
    user::user_types::UserId,
};

// Whether the caller may see a team's sales: its lead, or anyone with the view_member_sales permission
// (the owner always has it). Being in the team is not enough, because the list shows other members' sales.
// `caller_membership` is the caller's membership in the team's organization (from check_organization_membership).
pub fn can_view_team_sales(caller_membership: &OrganizationMembership, lead_id: &UserId, caller_id: &UserId) -> bool {
    is_team_lead_or_owner(caller_membership.is_owner, lead_id, caller_id)
        || caller_membership.has_permission(OrganizationPermission::ViewMemberSales)
}
