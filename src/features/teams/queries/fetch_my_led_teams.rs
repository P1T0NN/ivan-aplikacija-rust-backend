use sqlx::PgPool;

use crate::features::{
    subscriptions::helpers::get_locked_organization_ids::get_locked_organization_ids,
    teams::{teams_errors::TeamError, teams_types::LedTeam},
    user::user_types::UserId,
};

// Every team the caller leads, in any organization, for the "Delete account" screen: each one blocks deleting the account
// until it has a new lead. Uses the same filter as the check in request_account_deletion_code and delete_user_account,
// so an empty list means no team blocks it.
// Teams in locked organizations (not paid for) are left out like archived ones: nobody can pick a new lead there, so they
// go to the owner when the account is deleted.
// No paging: one user rarely leads many teams.
// `payments_enabled` is SUBSCRIPTION_PAYMENTS_ENABLED, passed in so the tests can check both.
pub async fn fetch_my_led_teams(
    db: &PgPool,
    caller_id: &UserId,
    payments_enabled: bool,
) -> Result<Vec<LedTeam>, TeamError> {
    // Reads the teams whose lead ("leadId") is the caller, each with its organization's name. Changes nothing.
    // Teams in archived organizations ("archivedAt" is set) are skipped: they don't block deleting the account.
    // Sorted by organization name, then team name (A to Z, ignoring case), with the ids last so the order never changes.
    // Returns one LedTeam { id, name, organization_id, organization_name } per team, or an empty Vec if they lead none.
    // Err(sqlx::Error) if the database call fails.
    // `AS "..."` renames each column to the struct's field name so query_as! can match them.
    // `!` tells sqlx the value is never NULL.
    let mut teams = sqlx::query_as!(
        LedTeam,
        r#"
        SELECT
            "team"."id" AS "id!",
            "team"."name" AS "name!",
            "organization"."id" AS "organization_id!",
            "organization"."name" AS "organization_name!"
        FROM "team"
        JOIN "organization" ON "organization"."id" = "team"."organizationId"
        WHERE "team"."leadId" = $1 AND "organization"."archivedAt" IS NULL
        ORDER BY LOWER("organization"."name"), "organization"."id", LOWER("team"."name"), "team"."id"
        "#,
        caller_id.0
    )
    .fetch_all(db)
    .await?;

    let locked_ids = get_locked_organization_ids(db, caller_id, payments_enabled).await?;
    teams.retain(|team| !locked_ids.contains(&team.organization_id));

    Ok(teams)
}
