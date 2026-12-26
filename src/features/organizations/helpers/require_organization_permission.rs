use sqlx::PgPool;
use uuid::Uuid;

use crate::features::{organizations::{helpers::check_organization_membership::check_organization_membership, organizations_errors::OrganizationError, organizations_types::{OrganizationMembership, OrganizationPermission}}, user::user_types::UserId};

pub async fn require_organization_permission(
    db: &PgPool,
    user_id: &UserId,
    organization_id: Uuid,
    permission: OrganizationPermission
) -> Result<OrganizationMembership, OrganizationError> {
    // NOTE FOR ME: No need for "&db" reference "&" because db is already a reference from db: &PgPool
    let caller_membership = check_organization_membership(db, user_id, organization_id).await?;

    let access_to_permission = caller_membership.has_permission(permission);
    if !access_to_permission {
        return Err(OrganizationError::InsufficientRole);
    }

    // NOTE FOR ME: I can do just Ok(caller_membership) here because caller_membership literally
    // already does inside OrganizationMembership { ... } result
    Ok(caller_membership)
}