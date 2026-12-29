use crate::{
    errors::{AppError, FieldError},
    features::{jobs::jobs_errors::JobError, resend::resend_errors::ResendError},
};

#[derive(Debug, thiserror::Error)]
pub enum OrganizationError {
    #[error("organization not found")]
    NotFound,
    #[error("user not found")]
    UserNotFound,
    #[error("organization slug already taken")]
    SlugTaken,
    #[error("use 1 to 64 lowercase letters, digits, or hyphens")]
    InvalidSlug,
    #[error("use 1 to 100 characters")]
    InvalidName,
    /// The caller is not in the organization. Shown to the client as "organization not found",
    /// so outsiders cannot tell which organizations exist.
    #[error("not a member of this organization")]
    NotAMember,
    /// The organization isn't paid for, so nobody can open it, its owner included (check_organization_membership).
    #[error("this organization is temporarily unavailable")]
    Locked,
    /// The caller is a member, but their role is too low for this action.
    #[error("your role does not allow this action")]
    InsufficientRole,
    #[error("user is already a member of this organization")]
    AlreadyMember,
    /// An organization has exactly one owner. The owner role can not be given to a member,
    /// and the owner can not be moved to another role or removed: only an ownership transfer changes the owner.
    #[error("the owner can only change by transferring ownership")]
    OwnershipTransferRequired,
    /// The member leads at least one team in this organization, so they can not leave it or be removed yet:
    /// each of those teams must be handed over to another team member first.
    /// The text fits both cases: the lead leaving, and someone else removing the lead.
    #[error("a team lead can not leave or be removed, transfer the team's leadership first")]
    TeamLeadTransferRequired,
    /// The ownership transfer changed nothing because the organization changed between the endpoint's checks
    /// and the transfer (the new owner left, or ownership already moved). The client can try again.
    #[error("ownership could not be transferred because the organization changed, try again")]
    OwnershipTransferConflict,
    /// The owner tried to transfer ownership to themselves.
    #[error("you are already the owner of this organization")]
    AlreadyOwner,
    #[error("member not found")]
    MemberNotFound,
    #[error("invitation not found")]
    InvitationNotFound,
    #[error("invitation has expired")]
    InvitationExpired,
    #[error("invitation was already accepted")]
    InvitationAlreadyAccepted,
    /// The logged-in user's email is not the one the invitation was sent to.
    #[error("this invitation was sent to a different email")]
    InvitationEmailMismatch,
    #[error("this email already has an open invitation")]
    AlreadyInvited,
    /// No organization has the join code the user typed (a typo, or the owner regenerated the code).
    #[error("no organization with this code")]
    JoinCodeNotFound,
    /// The user already asked to join this organization and nobody has accepted or declined it yet.
    #[error("you already asked to join this organization")]
    JoinRequestAlreadyPending,
    /// No join request with this id in this organization.
    #[error("join request not found")]
    JoinRequestNotFound,
    /// The join request was already accepted or declined (possibly by someone else a moment ago).
    #[error("this join request was already accepted or declined")]
    JoinRequestAlreadyDecided,
    /// Restoring an organization that is not archived.
    #[error("this organization is not deleted")]
    OrganizationNotArchived,
    /// Restoring an archived organization after its restore period ended (the daily cron has not deleted it yet).
    #[error("the restore period for this organization has ended")]
    RestorePeriodEnded,
    #[error("role not found")]
    RoleNotFound,
    #[error("a role with this name already exists")]
    RoleNameTaken,
    #[error("use 1 to 50 characters")]
    InvalidRoleName,
    /// Deleting a role that members still have. Raised by the "organizationRoleBlockDeleteInUse" trigger.
    #[error("members still have this role, move them to another role first")]
    RoleInUse,
    /// The owner role can not be renamed, have its permissions changed, or be deleted.
    #[error("the owner role can not be changed")]
    OwnerRoleLocked,
    /// The default role (the one new members get) can not be deleted.
    #[error("the role new members get can not be deleted")]
    DefaultRoleRequired,
    /// The invitation email could not be sent. The invitation is not saved, and the job tries again later.
    #[error(transparent)]
    InvitationEmail(ResendError),
    /// The job that sends the invitation could not be saved, so nothing will be sent. The inviter can try again.
    #[error(transparent)]
    InvitationJob(JobError),
    /// The job that stops or resumes the payments could not be saved. Then the organization is not archived, restored or
    /// transferred either.
    #[error(transparent)]
    SubscriptionJob(JobError),
    #[error(transparent)]
    Db(sqlx::Error),
}

/// Turns known constraint violations from the organizations migration into specific variants.
/// Unique indexes report their index name as the constraint, so
/// "organizationInvitationOpenEmailKey" is matched here too.
impl From<sqlx::Error> for OrganizationError {
    fn from(error: sqlx::Error) -> Self {
        match error.as_database_error().and_then(|error| error.constraint()) {
            Some("organizationSlugKey") => Self::SlugTaken,
            Some("organizationSlugFormat") => Self::InvalidSlug,
            Some("organizationNameLength") => Self::InvalidName,
            Some("organizationMemberPkey") => Self::AlreadyMember,
            Some("organizationMemberOrganizationIdFkey")
            | Some("organizationInvitationOrganizationIdFkey") => Self::NotFound,
            Some("organizationMemberUserIdFkey")
            | Some("organizationInvitationInvitedByFkey")
            | Some("organizationSubscriptionTrialUserIdFkey") => Self::UserNotFound,
            Some("organizationInvitationOpenEmailKey") => Self::AlreadyInvited,
            Some("organizationRoleOrganizationIdFkey") => Self::NotFound,
            Some("organizationRoleNameKey") => Self::RoleNameTaken,
            Some("organizationRoleNameLength") => Self::InvalidRoleName,
            Some("organizationMemberRoleIdFkey") | Some("organizationRolePermissionRoleIdFkey") => {
                Self::RoleNotFound
            }
            Some("organizationRoleInUse") => Self::RoleInUse,
            // The member became a team's lead between the check and the delete.
            Some("teamLeadIdFkey") => Self::TeamLeadTransferRequired,
            Some("organizationJoinRequestPendingKey") => Self::JoinRequestAlreadyPending,
            Some("organizationJoinRequestOrganizationIdFkey") => Self::NotFound,
            Some("organizationJoinRequestUserIdFkey") | Some("organizationJoinRequestDecidedByFkey") => {
                Self::UserNotFound
            }
            Some(_) | None => Self::Db(error),
        }
    }
}

impl From<OrganizationError> for AppError {
    fn from(error: OrganizationError) -> Self {
        match error {
            OrganizationError::NotFound | OrganizationError::NotAMember => {
                Self::NotFound("organization")
            }
            OrganizationError::Locked => Self::OrganizationLocked,
            OrganizationError::UserNotFound => Self::NotFound("user"),
            OrganizationError::MemberNotFound => Self::NotFound("member"),
            OrganizationError::InvitationNotFound => Self::NotFound("invitation"),
            OrganizationError::RoleNotFound => Self::NotFound("role"),
            OrganizationError::JoinCodeNotFound => Self::NotFound("organization"),
            OrganizationError::JoinRequestNotFound => Self::NotFound("join request"),
            OrganizationError::InsufficientRole | OrganizationError::InvitationEmailMismatch => {
                Self::Forbidden
            }
            error @ (OrganizationError::SlugTaken
            | OrganizationError::AlreadyMember
            | OrganizationError::OwnershipTransferRequired
            | OrganizationError::TeamLeadTransferRequired
            | OrganizationError::OwnershipTransferConflict
            | OrganizationError::AlreadyOwner
            | OrganizationError::InvitationExpired
            | OrganizationError::InvitationAlreadyAccepted
            | OrganizationError::AlreadyInvited
            | OrganizationError::JoinRequestAlreadyPending
            | OrganizationError::JoinRequestAlreadyDecided
            | OrganizationError::OrganizationNotArchived
            | OrganizationError::RestorePeriodEnded
            | OrganizationError::RoleNameTaken
            | OrganizationError::RoleInUse
            | OrganizationError::OwnerRoleLocked
            | OrganizationError::DefaultRoleRequired) => Self::Conflict(error.to_string()),
            error @ OrganizationError::InvalidSlug => {
                Self::Validation(vec![FieldError::new("slug", error.to_string())])
            }
            error @ (OrganizationError::InvalidName | OrganizationError::InvalidRoleName) => {
                Self::Validation(vec![FieldError::new("name", error.to_string())])
            }
            // ResendError already knows its HTTP answer (a generic 500, details only in the logs).
            OrganizationError::InvitationEmail(error) => error.into(),
            // Same for JobError.
            OrganizationError::InvitationJob(error) | OrganizationError::SubscriptionJob(error) => error.into(),
            OrganizationError::Db(error) => Self::internal(error),
        }
    }
}
