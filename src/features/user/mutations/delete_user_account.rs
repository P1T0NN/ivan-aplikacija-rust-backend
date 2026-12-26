use sqlx::PgPool;

use crate::{
    clock::clock_utils::clock_now,
    features::{
        audit_logs::mutations::record_audit_event::record_audit_event,
        background_queue::{background_queue_types::BackgroundQueue, utils::fire_and_forget::fire_and_forget},
        emails::utils::hash_email_otp::hash_email_otp,
        user::{user_config::ACCOUNT_DELETION_CODE_MAX_ATTEMPTS, user_errors::UserError, user_types::UserId},
    },
};

// Step 2 of deleting an account: checks the emailed code (request_account_deletion_code), then deletes the
// caller's "user" row. Postgres deletes everything that belongs to it in the same statement (ON DELETE CASCADE):
// Better Auth's sessions and accounts, memberships, affiliates, join requests, sent invitations and this code.
// Organizations the caller owns that are archived are deleted for good first, the same way the daily cron
// would delete them later (delete_expired_archived_organizations): they can't be restored without their owner.
// Audit log rows are kept (they have no foreign key), so the history of what the user did stays.
// DeletionCodeInvalid if no code was requested or it does not match (that counts as one wrong attempt),
// DeletionCodeExpired, DeletionCodeTooManyAttempts after ACCOUNT_DELETION_CODE_MAX_ATTEMPTS wrong codes.
// OwnsOrganizations if the caller owns an active organization (for example one was restored or ownership was
// transferred to them after asking for the code): the database trigger "organizationMemberBlockDeleteOwner"
// refuses the delete then, and nothing is deleted, not even the archived organizations.
// LeadsTeams if the caller leads a team in an active organization (checked again here, because they can become
// a lead after asking for the code). Nothing is deleted then.
// Teams the caller leads in someone else's archived organization go to that organization's owner, so they always
// have a lead ("leadId" can't be NULL) if the organization is restored.
// Records a "user.deleted" audit event after the change.
pub async fn delete_user_account(
    db: &PgPool,
    background_queue: BackgroundQueue,
    caller_id: &UserId,
    code: &str,
) -> Result<(), UserError> {
    // Everything happens in one transaction. The code's row is locked (FOR UPDATE) until the commit, so two
    // requests at the same time can't both use the same attempt: the second one waits for the first to finish.
    let mut transaction = db.begin().await?;

    // 1. Read the caller's code.
    // Reads the caller's account deletion code: its hash, how many wrong codes were sent, and when it expires.
    // Changes nothing, but locks the row until the transaction ends.
    // Returns Some(row), or None if the caller never asked for a code (or the user no longer exists).
    // Err(sqlx::Error) if the database call fails.
    // `AS "..."` renames each camelCase column to a snake_case field name.
    let deletion_code = sqlx::query!(
        r#"
        SELECT
            "codeHash" AS "code_hash",
            "attempts",
            "expiresAt" AS "expires_at"
        FROM "accountDeletionCode"
        WHERE "userId" = $1
        FOR UPDATE
        "#,
        caller_id.0
    )
    .fetch_optional(&mut *transaction)
    .await?;

    let Some(deletion_code) = deletion_code else {
        return Err(UserError::DeletionCodeInvalid);
    };

    if deletion_code.attempts >= ACCOUNT_DELETION_CODE_MAX_ATTEMPTS {
        return Err(UserError::DeletionCodeTooManyAttempts);
    }

    if deletion_code.expires_at <= clock_now() {
        return Err(UserError::DeletionCodeExpired);
    }

    // 2. Compare the code. A wrong one is counted and saved before answering.
    if deletion_code.code_hash != hash_email_otp(code) {
        // Counts one more wrong code for the caller.
        // Adds 1 to "attempts" of the caller's row in "accountDeletionCode". Changes one row.
        // Returns nothing. Err(sqlx::Error) if the database call fails.
        sqlx::query!(
            r#"
            UPDATE "accountDeletionCode"
            SET "attempts" = "attempts" + 1
            WHERE "userId" = $1
            "#,
            caller_id.0
        )
        .execute(&mut *transaction)
        .await?;

        transaction.commit().await?;

        return Err(UserError::DeletionCodeInvalid);
    }

    // 3. The caller must not lead any team.
    // Checks whether the caller is the lead ("leadId") of a team in any organization that is not archived
    // ("archivedAt" is NULL). Teams in archived organizations are skipped: nobody can open those to change the lead,
    // so they must not block the account (step 5 gives them a new lead). Changes nothing.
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
        ) AS "leads!"
        "#,
        caller_id.0
    )
    .fetch_one(&mut *transaction)
    .await?;

    if leads_teams {
        return Err(UserError::LeadsTeams);
    }

    // 4. Delete the caller's archived organizations for good.
    // Deletes every archived organization ("archivedAt" is not NULL) in which the caller's membership has the owner
    // role. ON DELETE CASCADE also deletes their roles, role permissions, members, invitations and join requests,
    // like the daily cron does. Active organizations are never touched here.
    // Returns the number of deleted organizations (not used). Err(sqlx::Error) if the database call fails.
    sqlx::query!(
        r#"
        DELETE FROM "organization"
        WHERE "archivedAt" IS NOT NULL
            AND "id" IN (
                SELECT "organizationMember"."organizationId"
                FROM "organizationMember"
                JOIN "organizationRole" ON "organizationRole"."id" = "organizationMember"."roleId"
                WHERE "organizationMember"."userId" = $1 AND "organizationRole"."isOwner"
            )
        "#,
        caller_id.0
    )
    .execute(&mut *transaction)
    .await?;

    // 5. Give the caller's remaining teams a new lead: the owner of the organization the team is in.
    // Only teams in other people's archived organizations are left here (step 3 refused active ones, step 4 deleted
    // the caller's own).
    // The lead must be a member of the team, so this first adds each owner to the teams the caller leads there.
    // Inserts one row into "teamMember" per team, and skips teams the owner is already in.
    // Returns the number of added rows (not used). Err(sqlx::Error) if the database call fails.
    sqlx::query!(
        r#"
        INSERT INTO "teamMember" ("teamId", "organizationId", "userId", "createdAt")
        SELECT "team"."id", "team"."organizationId", "organizationMember"."userId", $2
        FROM "team"
        JOIN "organization" ON "organization"."id" = "team"."organizationId"
        JOIN "organizationRole"
            ON "organizationRole"."organizationId" = "team"."organizationId" AND "organizationRole"."isOwner"
        JOIN "organizationMember" ON "organizationMember"."roleId" = "organizationRole"."id"
        WHERE "team"."leadId" = $1 AND "organization"."archivedAt" IS NOT NULL
        ON CONFLICT ("teamId", "userId") DO NOTHING
        "#,
        caller_id.0,
        clock_now()
    )
    .execute(&mut *transaction)
    .await?;

    // Makes the organization's owner the lead of every team the caller leads in an archived organization.
    // Changes "leadId" of those teams. Returns the number of changed teams (not used).
    // Err(sqlx::Error) if the database call fails.
    sqlx::query!(
        r#"
        UPDATE "team"
        SET "leadId" = "organizationMember"."userId"
        FROM "organization"
        JOIN "organizationRole"
            ON "organizationRole"."organizationId" = "organization"."id" AND "organizationRole"."isOwner"
        JOIN "organizationMember" ON "organizationMember"."roleId" = "organizationRole"."id"
        WHERE "organization"."id" = "team"."organizationId"
            AND "organization"."archivedAt" IS NOT NULL
            AND "team"."leadId" = $1
        "#,
        caller_id.0
    )
    .execute(&mut *transaction)
    .await?;

    // 6. Delete the account.
    // Deletes the caller's row from Better Auth's "user" table. Every row that references it with
    // ON DELETE CASCADE is deleted too ("session", "account", "organizationMember", "affiliate",
    // "organizationJoinRequest", "organizationInvitation" they sent, "accountDeletionCode"), and "decidedBy" on
    // join requests they decided becomes NULL. If the user still owns an active organization, the trigger
    // "organizationMemberBlockDeleteOwner" fails the whole statement with "organizationMemberOwnerRequired".
    // Returns how many rows were deleted: 1, or 0 if the user no longer exists. Err(sqlx::Error) if it fails.
    let deleted = sqlx::query!(
        r#"
        DELETE FROM "user"
        WHERE "id" = $1
        "#,
        caller_id.0
    )
    .execute(&mut *transaction)
    .await?;

    if deleted.rows_affected() == 0 {
        return Err(UserError::NotFound);
    }

    // The commit fails with "teamLeadIdFkey" (UserError::LeadsTeams) if the caller became a team's lead after step 3.
    transaction.commit().await?;

    // 7. Record who deleted their account, on the background queue (best effort, see AuditLogsSystemDesign.md).
    // The actor and the target are the same user: the audit row keeps their id after the account is gone.
    let audit_task = record_audit_event(
        db,
        caller_id.clone(),
        "user.deleted".to_string(),
        "user".to_string(),
        caller_id.0.clone(),
    );
    fire_and_forget(background_queue, audit_task);

    Ok(())
}
