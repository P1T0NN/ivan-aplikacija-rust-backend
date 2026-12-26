use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    clock::clock_utils::clock_now,
    features::{
        organizations::{
            helpers::check_organization_membership::check_organization_membership,
            organizations_errors::OrganizationError,
        },
        teams::{helpers::require_team_lead_or_owner::require_team_lead_or_owner, teams_errors::TeamError},
        user::user_types::UserId,
    },
};

// The caller (the team's lead or the organization's owner) adds a member of the organization (the target) to the team.
// The owner does not have to be in the team, and can also add themselves.
// Organization(NotAMember) if the caller is not in the organization (or it is archived),
// NotFound if the team is not in this organization or the caller may not see it,
// NotTeamLeadOrOwner if the caller is neither,
// Organization(MemberNotFound) if the target is not in the organization,
// AlreadyTeamMember if the target is already in the team.
pub async fn add_team_member(
    db: &PgPool,
    caller_id: &UserId,
    organization_id: Uuid,
    team_id: Uuid,
    target_user_id: &UserId,
) -> Result<(), TeamError> {
    // 1. The caller must be the team's lead or the organization's owner, and the team must be in this organization.
    require_team_lead_or_owner(db, caller_id, organization_id, team_id).await?;

    // 2. The target must be in the organization. NotAMember here means the *target* is missing, so it becomes
    // MemberNotFound ("member not found"), not "organization not found".
    match check_organization_membership(db, target_user_id, organization_id).await {
        Ok(_) => {}
        Err(OrganizationError::NotAMember) => return Err(OrganizationError::MemberNotFound.into()),
        Err(error) => return Err(error.into()),
    }

    // 3. Add the target to the team.
    // Inserts one row into "teamMember" linking the target to the team. Changes nothing else.
    // Returns nothing. Fails with "teamMemberPkey" if the target is already in the team (TeamError::AlreadyTeamMember),
    // "teamMemberTeamIdFkey" if the team was deleted after step 1 (TeamError::NotFound), or
    // "teamMemberOrganizationMemberFkey" if the target left the organization after step 2
    // (Organization(MemberNotFound)).
    let add_member = sqlx::query!(
        r#"
        INSERT INTO "teamMember" ("teamId", "organizationId", "userId", "createdAt")
        VALUES ($1, $2, $3, $4)
        "#,
        team_id,
        organization_id,
        target_user_id.0,
        clock_now()
    )
    .execute(db)
    .await;

    match add_member {
        Ok(_) => Ok(()),
        Err(error) => Err(error.into()),
    }
}
