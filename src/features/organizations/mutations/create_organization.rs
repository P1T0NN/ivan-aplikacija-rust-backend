use chrono::TimeDelta;
use chrono_tz::Tz;
use sqlx::PgPool;
use uuid::Uuid;

use crate::{clock::clock_utils::clock_now, features::{organizations::{organizations_config::ORGANIZATION_TRIAL_IN_DAYS, organizations_errors::OrganizationError, organizations_types::{CreateOrganizationResponse, OrganizationCurrency}, utils::get_organization_slug::get_organization_slug}, user::user_types::UserId}};

// Creates an organization with the user as its owner.
// `payments_enabled` is SUBSCRIPTION_PAYMENTS_ENABLED, passed in so the tests can check both:
// - false: the organization is free, and stays free if payments are turned on later.
// - true: it has to be paid for. If the user never had a free trial, this organization gets it
//   (ORGANIZATION_TRIAL_IN_DAYS). Otherwise it is locked until the owner pays.
// Never calls Stripe: the organization is saved even if Stripe is down, and the app asks for the payment link after.
pub async fn create_organization(
    db: &PgPool,
    user_id: UserId,
    organization_name: String,
    currency: OrganizationCurrency,
    time_zone: Tz,
    payments_enabled: bool,
) -> Result<CreateOrganizationResponse, OrganizationError> {
    let now = clock_now();

    let organization_id = Uuid::now_v7();
    let organization_slug = get_organization_slug(&organization_name);
    let owner_role_id = Uuid::now_v7();
    let member_role_id = Uuid::now_v7();
    let leaderboard_id = Uuid::now_v7();
    let trial_ends_at = now + TimeDelta::days(ORGANIZATION_TRIAL_IN_DAYS);

    // Creates the organization, its two starting roles and its leaderboard, and makes the user its owner, in one statement:
    // 1. inserts one row into "organization" with the given id, name, slug, currency, time zone and createdAt. "isFree" is
    //    the opposite of $11 (are payments on),
    // 2. inserts the 'Owner' role (isOwner: every permission, so it gets no permission rows),
    // 3. inserts the 'Member' role (isDefault: the role everyone who joins later gets). It starts with no permissions;
    //    the owner can add some later,
    // 4. inserts one row into "leaderboard" without a team: the one that ranks the organization's teams. It is named
    //    after the organization (cut to 50 characters, the longest name a leaderboard can have), ranks by money and has
    //    no prizes; the owner can change that later,
    // 5. only if payments are on: inserts one row into "organizationSubscription" with the user's free trial, which ends at
    //    $12. If the user already used their trial on another organization, "trialUserId" is a conflict and DO NOTHING
    //    skips the row. An organization without a row has no trial, so it is locked until someone pays. Because the
    //    database checks this, two requests at the same moment can't get two trials,
    // 6. inserts one row into "organizationMember" linking the user to the organization with the 'Owner' role.
    // `$8::"organizationCurrency"` and `as OrganizationCurrency` tell Postgres and sqlx the value is the currency enum.
    // `time_zone` is a chrono-tz `Tz`, and `.name()` gives the text that is saved, like "Europe/Belgrade".
    // All rows share the same createdAt. Steps 3 and 4 run even though nothing reads their result:
    // Postgres always runs INSERTs inside WITH.
    // One statement is all-or-nothing: if any insert fails, no row is saved.
    // Returns when the free trial ends, as it was saved, or NULL (None) if the organization got no trial.
    // Fails with "organizationSlugKey" if the slug is taken (OrganizationError::SlugTaken),
    // or "organizationMemberUserIdFkey" if the user does not exist (OrganizationError::UserNotFound).
    let saved_trial_ends_at = sqlx::query_scalar!(
        r#"
        WITH "newOrganization" AS (
            INSERT INTO "organization" ("id", "name", "slug", "createdAt", "currency", "timeZone", "isFree")
            VALUES ($1, $2, $3, $5, $8::"organizationCurrency", $9, NOT $11::boolean)
            RETURNING "id", "name", "createdAt"
        ),
        "ownerRole" AS (
            INSERT INTO "organizationRole" ("id", "organizationId", "name", "isOwner", "createdAt")
            SELECT $6, "id", 'Owner', TRUE, "createdAt" FROM "newOrganization"
            RETURNING "id", "organizationId", "createdAt"
        ),
        "memberRole" AS (
            INSERT INTO "organizationRole" ("id", "organizationId", "name", "isDefault", "createdAt")
            SELECT $7, "id", 'Member', TRUE, "createdAt" FROM "newOrganization"
            RETURNING "id"
        ),
        "newLeaderboard" AS (
            INSERT INTO "leaderboard" ("id", "organizationId", "name", "metric", "createdAt")
            SELECT $10, "id", rtrim(left("name", 50)), 'money', "createdAt" FROM "newOrganization"
        ),
        "newTrial" AS (
            INSERT INTO "organizationSubscription"
                ("organizationId", "trialUserId", "trialEndsAt", "trialEndsAtSource", "createdAt", "updatedAt")
            SELECT "id", $4, $12, 'trial', "createdAt", "createdAt" FROM "newOrganization" WHERE $11::boolean
            ON CONFLICT ("trialUserId") DO NOTHING
            RETURNING "trialEndsAt"
        )
        INSERT INTO "organizationMember" ("organizationId", "userId", "roleId", "createdAt")
        SELECT "organizationId", $4, "id", "createdAt" FROM "ownerRole"
        RETURNING (SELECT "trialEndsAt" FROM "newTrial") AS "trial_ends_at?"
        "#,
        organization_id,
        organization_name,
        organization_slug,
        user_id.0.as_str(),
        now,
        owner_role_id,
        member_role_id,
        currency as OrganizationCurrency,
        time_zone.name(),
        leaderboard_id,
        payments_enabled,
        trial_ends_at
    )
    .fetch_one(db)
    .await;

    match saved_trial_ends_at {
        Ok(trial_ends_at) => Ok(CreateOrganizationResponse {
            organization_id,
            needs_payment: payments_enabled && trial_ends_at.is_none(),
            trial_ends_at,
        }),
        Err(error) => Err(error.into()),
    }
}
