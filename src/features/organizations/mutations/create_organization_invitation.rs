use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    clock::clock_utils::clock_now,
    features::{
        jobs::{
            jobs_config::INVITE_USER_BY_EMAIL_JOB, jobs_errors::JobError, jobs_types::JobQueue,
            utils::enqueue_job::enqueue_job,
        },
        organizations::{
            helpers::require_organization_permission::require_organization_permission,
            organizations_errors::OrganizationError,
            organizations_types::{InviteUserByEmailJob, OrganizationPermission},
        },
        translations::translations_types::Locale,
        user::user_types::UserId,
    },
};

// The caller invites someone to the organization by typing an email address.
// Only users who already have an account on the platform get an invitation. The caller is never told whether
// that email has an account or already has an invitation: the answer is the same either way.
// To keep even the answer's timing the same, only the permission check happens here; looking up the email,
// saving the invitation and sending the email run afterwards as a job (invite_user_by_email).
// The job is saved in Postgres, so it survives a restart, and it is tried again if the email can't be sent.
// NotAMember if the caller is not a member, InsufficientRole without invite_members, AlreadyMember if a member of
// this organization already uses that email (safe to say: it is about this organization, not the platform). Anything after that is
// never reported to the caller: failures are saved on the job ("lastError"), and PostHog gets a report if every attempt fails.
// InvitationJob if the job could not be saved: then nothing will be sent, so the caller must know.
// Takes `caller_id` and `email` by value (owned, not borrowed), because they are moved into the job's payload.
pub async fn create_organization_invitation(
    db: &PgPool,
    jobs: &JobQueue,
    caller_id: UserId,
    organization_id: Uuid,
    email: String,
    locale: Locale,
) -> Result<(), OrganizationError> {
    // 1. The caller must be a member with the invite_members permission.
    // This one is safe to answer: it only tells the caller about themselves.
    require_organization_permission(db, &caller_id, organization_id, OrganizationPermission::InviteMembers).await?;

    // 2. The email must not belong to someone who is already a member of this organization.
    // This one is safe to answer too: it only says who is in *this* organization (members can already see each other),
    // not whether an email has an account on the platform. It runs here, before the answer, so the caller can be told.
    // Checks whether any member of the organization has a user account with this email (ignoring case). Changes nothing.
    // Returns true if such a member exists, false if not. Err(sqlx::Error) if the database call fails.
    // `!` tells sqlx EXISTS(...) is never NULL, so the value is `bool`, not `Option<bool>`.
    let is_already_member = sqlx::query_scalar!(
        r#"
        SELECT EXISTS (
            SELECT 1
            FROM "organizationMember"
            JOIN "user" ON "user"."id" = "organizationMember"."userId"
            WHERE "organizationMember"."organizationId" = $1 AND lower("user"."email") = lower($2)
        ) AS "is_member!"
        "#,
        organization_id,
        email
    )
    .fetch_one(db)
    .await?;

    if is_already_member {
        return Err(OrganizationError::AlreadyMember);
    }

    // 3. Save a job that does the rest, so the answer takes the same time whether or not the email has an account.
    let job = InviteUserByEmailJob { inviter_id: caller_id, organization_id, email, locale };

    // Turns the struct into the JSON that is saved in the job's "payload" column.
    let payload = match serde_json::to_value(job) {
        Ok(payload) => payload,
        Err(error) => return Err(OrganizationError::InvitationJob(JobError::Payload(error))),
    };

    // None, None: a new job, not a failed attempt of an existing one. clock_now(): run it as soon as possible.
    let saved_job = enqueue_job(jobs, None, None, INVITE_USER_BY_EMAIL_JOB.to_string(), payload, clock_now()).await;

    if let Err(error) = saved_job {
        return Err(OrganizationError::InvitationJob(error));
    }

    Ok(())
}
