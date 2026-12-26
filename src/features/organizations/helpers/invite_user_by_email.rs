use chrono::TimeDelta;
use uuid::Uuid;

use crate::{
    clock::clock_utils::clock_now,
    features::{
        organizations::{
            organizations_config::ORGANIZATION_INVITATION_EXPIRES_IN_DAYS,
            organizations_errors::OrganizationError,
        },
        resend::mutations::send_organization_invitation_email::send_organization_invitation_email,
        translations::translations_types::Locale,
        user::user_types::UserId,
    },
    state::AppState,
};

// The background part of create_organization_invitation: it runs on the background queue, after the caller already
// got their answer. Finds the platform user with this email, saves the invitation and sends the invitation email.
// Every "nothing to do" case returns Ok(()) quietly: the caller already got their answer.
// Only real failures (database, email) return an error, which the task in create_organization_invitation writes to the server log.
pub async fn invite_user_by_email(
    state: &AppState,
    inviter_id: &UserId,
    organization_id: Uuid,
    email: &str,
    locale: Locale,
) -> Result<(), OrganizationError> {
    // 1. Find the platform user with this email (ignoring case). No account: nothing to do.
    // Reads the id and the email of the user whose email matches, ignoring case. Changes nothing.
    // Returns Some({ id, email }) if such a user exists, None if not. Err(sqlx::Error) if the database call fails.
    let user = sqlx::query!(
        r#"
        SELECT "id", "email"
        FROM "user"
        WHERE lower("email") = lower($1)
        "#,
        email
    )
    .fetch_optional(&state.db)
    .await?;

    let Some(user) = user else {
        return Ok(());
    };

    // (Whether they are already a member was checked before the answer, in create_organization_invitation.)

    // 2. Read the names that go into the email.
    // Reads the organization's name and the inviting user's name. Changes nothing.
    // Returns one row { organization_name, inviter_name }, or None if either is gone by now
    // (the organization was deleted or the inviter's account removed since the request): nothing to do then.
    // Err(sqlx::Error) if the database call fails.
    // `!` tells sqlx neither column is NULL (it can't always prove that when reading from two tables).
    let names = sqlx::query!(
        r#"
        SELECT
            "organization"."name" AS "organization_name!",
            "user"."name" AS "inviter_name!"
        FROM "organization", "user"
        WHERE "organization"."id" = $1 AND "user"."id" = $2
        "#,
        organization_id,
        inviter_id.0
    )
    .fetch_optional(&state.db)
    .await?;

    let Some(names) = names else {
        return Ok(());
    };

    // 3. Prepare the invitation.
    let invitation_id = Uuid::now_v7();
    let now = clock_now();
    let expires_at = now + TimeDelta::days(ORGANIZATION_INVITATION_EXPIRES_IN_DAYS);

    // 4. Save the invitation and send the email inside one transaction: the invitation is only kept (committed)
    // if the email was sent. If anything fails before the commit, the transaction is dropped and sqlx rolls it back.
    let mut transaction = state.db.begin().await?;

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
        organization_id,
        user.email,
        inviter_id.0,
        expires_at,
        now
    )
    .fetch_optional(&mut *transaction)
    .await?;

    // A valid invitation already exists: nothing to do (the transaction is dropped, nothing changed anyway).
    if saved_invitation_id.is_none() {
        return Ok(());
    }

    let send_email = send_organization_invitation_email(
        &state.resend,
        &state.resend_from_email,
        &user.email,
        &names.organization_name,
        &names.inviter_name,
        locale,
    )
    .await;

    if let Err(error) = send_email {
        return Err(OrganizationError::InvitationEmail(error));
    }

    transaction.commit().await?;

    Ok(())
}
