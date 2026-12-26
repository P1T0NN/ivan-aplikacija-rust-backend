use chrono_tz::Tz;
use sqlx::PgPool;
use uuid::Uuid;

use crate::{clock::clock_utils::clock_now, features::{organizations::{organizations_errors::OrganizationError, organizations_types::OrganizationCurrency, utils::get_organization_slug::get_organization_slug}, user::user_types::UserId}};

pub async fn create_organization(
    db: &PgPool,
    user_id: UserId,
    organization_name: String,
    currency: OrganizationCurrency,
    time_zone: Tz
) -> Result<(), OrganizationError> {
    let now = clock_now();

    let organization_id = Uuid::now_v7();
    let organization_slug = get_organization_slug(&organization_name);
    let owner_role_id = Uuid::now_v7();
    let member_role_id = Uuid::now_v7();
    let leaderboard_id = Uuid::now_v7();

    // Creates the organization, its two starting roles and its leaderboard, and makes the user its owner, in one statement:
    // 1. inserts one row into "organization" with the given id, name, slug, currency, time zone and createdAt,
    // 2. inserts the 'Owner' role (isOwner: every permission, so it gets no permission rows),
    // 3. inserts the 'Member' role (isDefault: the role everyone who joins later gets). It starts with no permissions;
    //    the owner can add some later,
    // 4. inserts one row into "leaderboard" without a team: the one that ranks the organization's teams. It is named
    //    after the organization (cut to 50 characters, the longest name a leaderboard can have), ranks by money and has
    //    no prizes; the owner can change that later,
    // 5. inserts one row into "organizationMember" linking the user to the organization with the 'Owner' role.
    // `$8::"organizationCurrency"` and `as OrganizationCurrency` tell Postgres and sqlx the value is the currency enum.
    // `time_zone` is a chrono-tz `Tz`, and `.name()` gives the text that is saved, like "Europe/Belgrade".
    // All rows share the same createdAt. Steps 3 and 4 run even though nothing reads their result:
    // Postgres always runs INSERTs inside WITH.
    // One statement is all-or-nothing: if any insert fails, no row is saved.
    // Returns nothing but the number of rows inserted into "organizationMember" (1).
    // Fails with "organizationSlugKey" if the slug is taken (OrganizationError::SlugTaken),
    // or "organizationMemberUserIdFkey" if the user does not exist (OrganizationError::UserNotFound).
    let insert_organization = sqlx::query!(
        r#"
        WITH "newOrganization" AS (
            INSERT INTO "organization" ("id", "name", "slug", "createdAt", "currency", "timeZone")
            VALUES ($1, $2, $3, $5, $8::"organizationCurrency", $9)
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
        )
        INSERT INTO "organizationMember" ("organizationId", "userId", "roleId", "createdAt")
        SELECT "organizationId", $4, "id", "createdAt" FROM "ownerRole"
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
        leaderboard_id
    )
    .execute(db)
    .await;

    if let Err(error) = insert_organization {
        return Err(error.into());
    }

    Ok(())
}
