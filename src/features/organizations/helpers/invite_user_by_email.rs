use chrono::TimeDelta;
use resend_rs::Resend;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::{
    clock::clock_utils::clock_now,
    features::{
        organizations::{
            organizations_config::ORGANIZATION_INVITATION_EXPIRES_IN_DAYS,
            organizations_errors::OrganizationError,
            organizations_types::InviteUserByEmailJob,
        },
        resend::mutations::send_organization_invitation_email::send_organization_invitation_email,
    },
};

// The background part of create_organization_invitation: the "invite_user_by_email" job, run by dispatch_job after the
// caller already got their answer. Finds the platform user with this email, saves the invitation and sends the email.
// Every "nothing to do" case returns Ok(()) quietly: the caller already got their answer, and the job is done.
// Only real failures (database, email) return an error, and then the job runs again later (see JobsSystemDesign.md).
// `connection` is the job's transaction. The worker commits it if this returns Ok, together with marking the job as
// done, and rolls it back on an error. So the invitation is only kept if the email was sent, and a retry starts clean.
pub async fn invite_user_by_email(
    connection: &mut PgConnection,
    resend: &Resend,
    resend_from_email: &str,
    job_id: &Uuid,
    job: &InviteUserByEmailJob,
) -> Result<(), OrganizationError> {
    // 1. Find the platform user with this email (ignoring case). No account: nothing to do.
    // Being a member was already checked before the answer, but a retry can run much later, and they may have joined
    // with the join code since then. So members are skipped here too.
    // Reads the id and the email of the user whose email matches, ignoring case, unless they are a member of the
    // organization ($2). Changes nothing.
    // Returns Some({ id, email }) if there is such a user, None if not. Err(sqlx::Error) if the database call fails.
    let user = sqlx::query!(
        r#"
        SELECT "id", "email"
        FROM "user"
        WHERE lower("email") = lower($1)
            AND NOT EXISTS (
                SELECT 1
                FROM "organizationMember"
                WHERE "organizationMember"."organizationId" = $2
                    AND "organizationMember"."userId" = "user"."id"
            )
        "#,
        job.email,
        job.organization_id
    )
    .fetch_optional(&mut *connection)
    .await?;

    let Some(user) = user else {
        return Ok(());
    };

    // 2. Read the names that go into the email.
    // Reads the organization's name and the inviting user's name. Changes nothing.
    // Returns one row { organization_name, inviter_name }, or None if either is gone by now
    // (the organization was archived or deleted, or the inviter's account removed, since the request): nothing to do then.
    // Err(sqlx::Error) if the database call fails.
    // `!` tells sqlx neither column is NULL (it can't always prove that when reading from two tables).
    let names = sqlx::query!(
        r#"
        SELECT
            "organization"."name" AS "organization_name!",
            "user"."name" AS "inviter_name!"
        FROM "organization", "user"
        WHERE "organization"."id" = $1 AND "organization"."archivedAt" IS NULL AND "user"."id" = $2
        "#,
        job.organization_id,
        job.inviter_id.0
    )
    .fetch_optional(&mut *connection)
    .await?;

    let Some(names) = names else {
        return Ok(());
    };

    // 3. Prepare the invitation.
    let invitation_id = Uuid::now_v7();
    let now = clock_now();
    let expires_at = now + TimeDelta::days(ORGANIZATION_INVITATION_EXPIRES_IN_DAYS);

    // 4. Save the invitation, then send the email. Both happen inside the job's transaction (see the top).
    // Saves the invitation, or renews an expired one for the same email.
    // Inserts one row into "organizationInvitation" with the given id, organization, email (as the user's account
    // has it), inviter, expiry and createdAt. If this email (ignoring case) already has an open invitation
    // (not accepted yet) in this organization, the unique index "organizationInvitationOpenEmailKey" makes it a conflict:
    //   - if that invitation has expired ("expiresAt" <= now), it is updated with the new inviter, expiry and createdAt,
    //     and keeps its id;
    //   - if it is still valid, nothing is changed and no row is returned.
    // Returns Some(id) of the saved or renewed invitation, or None if a valid invitation already exists.
    // Err(sqlx::Error) if the database call fails.
    let saved_invitation_id = sqlx::query_scalar!(
        r#"
        INSERT INTO "organizationInvitation"
            ("id", "organizationId", "email", "invitedBy", "expiresAt", "createdAt")
        VALUES ($1, $2, $3, $4, $5, $6)
        ON CONFLICT ("organizationId", lower("email")) WHERE "acceptedAt" IS NULL
        DO UPDATE SET
            "email" = EXCLUDED."email",
            "invitedBy" = EXCLUDED."invitedBy",
            "expiresAt" = EXCLUDED."expiresAt",
            "createdAt" = EXCLUDED."createdAt"
        WHERE "organizationInvitation"."expiresAt" <= $6
        RETURNING "id"
        "#,
        invitation_id,
        job.organization_id,
        user.email,
        job.inviter_id.0,
        expires_at,
        now
    )
    .fetch_optional(&mut *connection)
    .await?;

    // A valid invitation already exists: nothing to do.
    if saved_invitation_id.is_none() {
        return Ok(());
    }

    // The job's id is the same on every attempt, so if the email was sent but the commit failed, the next attempt
    // uses the same key and Resend does not send the email a second time.
    let idempotency_key = format!("{job_id}:invitation-email");

    let send_email = send_organization_invitation_email(
        resend,
        resend_from_email,
        &user.email,
        &names.organization_name,
        &names.inviter_name,
        job.locale,
        &idempotency_key,
    )
    .await;

    if let Err(error) = send_email {
        return Err(OrganizationError::InvitationEmail(error));
    }

    Ok(())
}
