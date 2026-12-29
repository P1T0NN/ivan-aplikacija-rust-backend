use chrono::TimeDelta;

use crate::{
    clock::clock_utils::clock_now,
    features::{
        emails::utils::{generate_email_otp::generate_email_otp, hash_email_otp::hash_email_otp},
        resend::mutations::send_account_deletion_code_email::send_account_deletion_code_email,
        subscriptions::helpers::get_locked_organization_ids::get_locked_organization_ids,
        translations::translations_types::Locale,
        user::{user_config::ACCOUNT_DELETION_CODE_EXPIRES_IN_MINUTES, user_errors::UserError, user_types::UserId},
    },
    state::AppState,
};

// Step 1 of deleting an account: emails the caller a 6-digit code, which DELETE /me (delete_user_account) checks.
// Asking again replaces the previous code (the old one stops working) and resets the wrong-attempts count.
// OwnsOrganizations if the caller owns any active organization: the owner must transfer or delete it first,
// and this is checked here so no email is sent for an account that can't be deleted yet.
// LeadsTeams if the caller leads a team in an active organization: they must transfer its leadership first.
// Archived organizations don't block: delete_user_account deletes them for good together with the account.
// Teams in locked organizations (not paid for) don't block either: nobody can pick a new lead there, so delete_user_account
// gives them to the owner. Owning a locked organization does block: the owner can still delete it.
// `payments_enabled` is SUBSCRIPTION_PAYMENTS_ENABLED, passed in so the tests can check both.
// NotFound if the caller's "user" row is gone. Email if Resend fails (then no code is saved).
pub async fn request_account_deletion_code(
    state: &AppState,
    caller_id: &UserId,
    locale: Locale,
    payments_enabled: bool,
) -> Result<(), UserError> {
    // 1. The caller must not own any active organization.
    // Checks whether the caller has a membership with the owner role in any organization that is not archived
    // ("archivedAt" is NULL). Archived ones are skipped: they are deleted together with the account. Changes nothing.
    // Returns true if they own at least one active organization, false if none. Err(sqlx::Error) if the database call fails.
    // `!` tells sqlx EXISTS(...) is never NULL, so the value is `bool`, not `Option<bool>`.
    let owns_organizations = sqlx::query_scalar!(
        r#"
        SELECT EXISTS (
            SELECT 1
            FROM "organizationMember"
            JOIN "organizationRole" ON "organizationRole"."id" = "organizationMember"."roleId"
            JOIN "organization" ON "organization"."id" = "organizationMember"."organizationId"
            WHERE "organizationMember"."userId" = $1
                AND "organizationRole"."isOwner"
                AND "organization"."archivedAt" IS NULL
        ) AS "owns!"
        "#,
        caller_id.0
    )
    .fetch_one(&state.db)
    .await?;

    if owns_organizations {
        return Err(UserError::OwnsOrganizations);
    }

    // 2. The caller must not lead any team.
    let locked_ids = get_locked_organization_ids(&state.db, caller_id, payments_enabled).await?;

    // Checks whether the caller is the lead ("leadId") of a team in any organization that is not archived
    // ("archivedAt" is NULL). Teams in archived organizations are skipped: nobody can open those to change the lead,
    // so they must not block the account. The same for teams in locked organizations ($2). Changes nothing.
    // Returns true if they lead at least one such team, false if none. Err(sqlx::Error) if the database call fails.
    // `!` tells sqlx EXISTS(...) is never NULL, so the value is `bool`, not `Option<bool>`.
    let leads_teams = sqlx::query_scalar!(
        r#"
        SELECT EXISTS (
            SELECT 1
            FROM "team"
            JOIN "organization" ON "organization"."id" = "team"."organizationId"
            WHERE "team"."leadId" = $1
                AND "organization"."archivedAt" IS NULL
                AND "organization"."id" <> ALL($2)
        ) AS "leads!"
        "#,
        caller_id.0,
        &locked_ids
    )
    .fetch_one(&state.db)
    .await?;

    if leads_teams {
        return Err(UserError::LeadsTeams);
    }

    // 3. Find where to send the code: the email of the caller's own account.
    // Reads the caller's email from Better Auth's "user" table. Changes nothing.
    // Returns Some(email), or None if the user no longer exists. Err(sqlx::Error) if the database call fails.
    let email = sqlx::query_scalar!(
        r#"
        SELECT "email"
        FROM "user"
        WHERE "id" = $1
        "#,
        caller_id.0
    )
    .fetch_optional(&state.db)
    .await?;

    let Some(email) = email else {
        return Err(UserError::NotFound);
    };

    let code = generate_email_otp();
    let now = clock_now();
    let expires_at = now + TimeDelta::minutes(ACCOUNT_DELETION_CODE_EXPIRES_IN_MINUTES);

    // 4. Save the code and send the email inside one transaction: the code is only kept (committed) if the email
    // was sent. If anything fails before the commit, the transaction is dropped and sqlx rolls it back.
    let mut transaction = state.db.begin().await?;

    // Saves the new code for the caller, replacing any earlier one.
    // Inserts one row into "accountDeletionCode" with the caller's id, the code's hash, 0 attempts, the expiry
    // and createdAt. If the caller already has a row (the primary key is "userId"), that row is updated instead:
    // new hash, attempts back to 0, new expiry and createdAt, so the earlier code stops working.
    // Returns nothing. Err(sqlx::Error) if the database call fails.
    sqlx::query!(
        r#"
        INSERT INTO "accountDeletionCode" ("userId", "codeHash", "attempts", "expiresAt", "createdAt")
        VALUES ($1, $2, 0, $3, $4)
        ON CONFLICT ("userId") DO UPDATE SET
            "codeHash" = EXCLUDED."codeHash",
            "attempts" = 0,
            "expiresAt" = EXCLUDED."expiresAt",
            "createdAt" = EXCLUDED."createdAt"
        "#,
        caller_id.0,
        hash_email_otp(&code),
        expires_at,
        now
    )
    .execute(&mut *transaction)
    .await?;

    send_account_deletion_code_email(&state.resend, &state.resend_from_email, &email, &code, locale).await?;

    transaction.commit().await?;

    Ok(())
}
