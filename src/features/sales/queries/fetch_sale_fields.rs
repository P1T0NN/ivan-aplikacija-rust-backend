use sqlx::PgPool;
use uuid::Uuid;

use crate::features::{
    organizations::{
        helpers::require_organization_permission::require_organization_permission,
        organizations_types::OrganizationPermission,
    },
    sales::{helpers::get_sale_fields::get_sale_fields, sales_errors::SaleError, sales_types::SaleField},
    user::user_types::UserId,
};

// The caller reads the organization's custom sale fields, for the "Manage sale fields" page.
// (The "Record a Sale" page gets them from fetch_my_sale_organizations, which every member may use.)
// Organization(NotAMember) if the caller is not in the organization (or it is archived),
// Organization(InsufficientRole) without edit_organization.
pub async fn fetch_sale_fields(
    db: &PgPool,
    caller_id: &UserId,
    organization_id: Uuid,
) -> Result<Vec<SaleField>, SaleError> {
    require_organization_permission(db, caller_id, organization_id, OrganizationPermission::EditOrganization).await?;

    get_sale_fields(db, organization_id).await
}
