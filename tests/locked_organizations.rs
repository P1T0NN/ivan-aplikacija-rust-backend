// What still works in an organization that isn't paid for, and what doesn't. Payments are "on" in every call here, whatever
// SUBSCRIPTION_PAYMENTS_ENABLED says. Every table used here is a TEMP copy on the test's only connection, so the real
// tables are never read or changed.
use axum::http::StatusCode;
use rust_starting_template::{
    errors::AppError,
    features::{
        auth::auth_types::JwksCache,
        background_queue::background_queue_types::BackgroundQueue,
        jobs::jobs_types::JobQueue,
        organizations::{
            helpers::{
                accept_invitation_by_id::accept_invitation_by_id,
                check_organization_membership::check_organization_membership,
                check_organization_membership_even_if_locked::check_organization_membership_even_if_locked,
            },
            mutations::{
                archive_organization::archive_organization, leave_organization::leave_organization, request_to_join_organization::request_to_join_organization,
                restore_organization::restore_organization,
                transfer_organization_ownership::transfer_organization_ownership,
            },
            organizations_config::SUBSCRIPTION_PAYMENTS_ENABLED,
            organizations_errors::OrganizationError,
            queries::fetch_my_organizations::fetch_my_organizations,
        },
        sales::queries::fetch_my_sale_organizations::fetch_my_sale_organizations,
        subscriptions::{
            helpers::{
                check_organization_locked::check_organization_locked,
                get_organization_subscription::get_organization_subscription,
            },
            subscriptions_types::{LockReason, LocksAtReason, NewOrganizationAccess},
        },
        teams::queries::fetch_my_led_teams::fetch_my_led_teams,
        user::user_types::UserId,
    },
    state::AppState,
};
use sqlx::{PgPool, postgres::PgPoolOptions};
use uuid::Uuid;

const LOCKED: Uuid = Uuid::from_u128(1);
const FREE: Uuid = Uuid::from_u128(2);
const INVITATION: Uuid = Uuid::from_u128(9);

#[tokio::test]
async fn locked_organization_is_refused_with_its_own_error() {
    let db = locked_test_pool().await;
    let owner = UserId("owner".into());

    assert!(check_organization_locked(&db, LOCKED, true).await.unwrap());
    assert!(!check_organization_locked(&db, FREE, true).await.unwrap());
    assert!(!check_organization_locked(&db, LOCKED, false).await.unwrap(), "payments off");

    // The check every endpoint uses follows the real setting, the other one never refuses a member.
    let checked = check_organization_membership(&db, &owner, LOCKED).await;
    assert_eq!(matches!(checked, Err(OrganizationError::Locked)), SUBSCRIPTION_PAYMENTS_ENABLED);
    assert!(check_organization_membership_even_if_locked(&db, &owner, LOCKED).await.unwrap().is_owner);

    // An outsider doesn't find out that it exists.
    let outsider = check_organization_membership(&db, &UserId("outsider".into()), LOCKED).await;
    assert!(matches!(outsider, Err(OrganizationError::NotAMember)));

    let error = AppError::from(OrganizationError::Locked);
    assert_eq!((error.status(), error.code()), (StatusCode::LOCKED, "organization_locked"));
}

#[tokio::test]
async fn only_the_owner_sees_why_it_is_locked() {
    let db = locked_test_pool().await;
    let list = async |user: &str| fetch_my_organizations(&db, UserId(user.into()), 10, 0, true).await.unwrap().organizations;

    // Sorted by name: "Free", then "Locked".
    let owners = list("owner").await;
    assert_eq!((owners[0].is_locked, owners[0].lock_reason), (false, None));
    assert_eq!((owners[1].is_locked, owners[1].lock_reason), (true, Some(LockReason::TrialEnded)));

    let leads = list("lead").await;
    assert_eq!((leads[0].is_locked, leads[0].lock_reason, leads[0].locks_at), (true, None, None));
    assert_eq!(leads[0].owner_name.as_deref(), Some("owner"));

    // No sale can be recorded there.
    let sales = fetch_my_sale_organizations(&db, &UserId("owner".into()), true).await.unwrap();
    assert_eq!(sales.iter().map(|organization| organization.id).collect::<Vec<_>>(), [FREE]);
}

#[tokio::test]
async fn nobody_can_join_a_locked_organization() {
    let db = locked_test_pool().await;
    let outsider = UserId("outsider".into());

    let join = request_to_join_organization(&db, &outsider, "K7QM4XPA", true).await;
    assert!(matches!(join, Err(OrganizationError::Locked)), "{join:?}");

    let accept = accept_invitation_by_id(&db, &outsider, INVITATION, true).await;
    assert!(matches!(accept, Err(OrganizationError::Locked)), "{accept:?}");

    // The invitation was not used up: it works once the organization is open again.
    assert_eq!(accept_invitation_by_id(&db, &outsider, INVITATION, false).await.unwrap(), LOCKED);
}

#[tokio::test]
async fn team_lead_can_leave_a_locked_organization_and_the_owner_gets_the_team() {
    let db = locked_test_pool().await;
    let lead = UserId("lead".into());

    // While it is open, the team needs a new lead first. Locked, it doesn't block them.
    let refused = leave_organization(&db, &lead, LOCKED, false).await;
    assert!(matches!(refused, Err(OrganizationError::TeamLeadTransferRequired)), "{refused:?}");
    assert_eq!(fetch_my_led_teams(&db, &lead, false).await.unwrap().len(), 1);
    assert!(fetch_my_led_teams(&db, &lead, true).await.unwrap().is_empty());

    leave_organization(&db, &lead, LOCKED, true).await.unwrap();

    // Reads who leads the only team, and if they are a member of it. Changes nothing.
    let team = sqlx::query!(
        r#"
        SELECT
            "leadId" AS "lead_id",
            EXISTS (
                SELECT 1 FROM "teamMember" WHERE "teamId" = "team"."id" AND "userId" = "team"."leadId"
            ) AS "is_member!"
        FROM "team"
        "#
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!((team.lead_id.as_str(), team.is_member), ("owner", true));

    // The owner still can't leave.
    let owner = leave_organization(&db, &UserId("owner".into()), LOCKED, true).await;
    assert!(matches!(owner, Err(OrganizationError::OwnershipTransferRequired)), "{owner:?}");
}

#[tokio::test]
async fn owner_can_delete_a_locked_organization_and_a_job_stops_its_payments() {
    let db = locked_test_pool().await;
    let state = test_state(db.clone());
    let owner = UserId("owner".into());

    // Nobody ever paid for this one, so there is nothing to stop.
    archive_organization(&state, &owner, FREE).await.unwrap();
    assert_eq!(jobs(&db).await, 0);

    archive_organization(&state, &owner, LOCKED).await.unwrap();
    assert_eq!(jobs(&db).await, 1);

    restore_organization(&state, &owner, LOCKED).await.unwrap();
    assert_eq!(jobs(&db).await, 2);
}

#[tokio::test]
async fn new_owner_does_not_get_the_old_owners_card() {
    let db = locked_test_pool().await;
    let state = test_state(db.clone());
    let new_owner = UserId("lead".into());

    // The owner pays: the month ends in 10 days. Changes the one row, returns when that is.
    let paid_until = sqlx::query_scalar!(
        r#"
        UPDATE "organizationSubscription"
        SET "stripeSubscriptionId" = 'sub_1', "status" = 'active', "currentPeriodEnd" = now() + INTERVAL '10 days'
        RETURNING "currentPeriodEnd"
        "#
    )
    .fetch_one(&db)
    .await
    .unwrap();

    transfer_organization_ownership(&state, &UserId("owner".into()), LOCKED, &new_owner).await.unwrap();

    // Nothing of the old owner is left, and a job stops their payments.
    let subscription = get_organization_subscription(&db, LOCKED).await.unwrap();
    assert_eq!((subscription.stripe_customer_id, subscription.stripe_subscription_id), (None, None));
    assert_eq!(subscription.status, None);
    assert_eq!(jobs(&db).await, 1);

    // The new owner sees that it is still open, and until when.
    let organizations = fetch_my_organizations(&db, new_owner.clone(), 10, 0, true).await.unwrap().organizations;
    assert!(organizations[0].is_owner);
    assert_eq!((organizations[0].is_locked, organizations[0].locks_at), (false, paid_until));
    assert_eq!(organizations[0].locks_at_reason, Some(LocksAtReason::PreviousOwner));

    // The old owner gets it back. The organization once used their free trial, but this time is from the paid month.
    let old_owner = UserId("owner".into());
    transfer_organization_ownership(&state, &new_owner, LOCKED, &old_owner).await.unwrap();
    let organizations = fetch_my_organizations(&db, old_owner, 10, 0, true).await.unwrap().organizations;
    assert_eq!(organizations[1].locks_at, paid_until);
    assert_eq!(organizations[1].locks_at_reason, Some(LocksAtReason::PreviousOwner));
}

#[tokio::test]
async fn free_trial_is_only_called_a_trial_for_the_owner_who_used_it() {
    let db = locked_test_pool().await;
    let state = test_state(db.clone());
    let (owner, lead) = (UserId("owner".into()), UserId("lead".into()));
    let list = async |user: &UserId| fetch_my_organizations(&db, user.clone(), 10, 0, true).await.unwrap();

    // The owner's trial is still running and nobody ever opened the payment page. Changes the one row, returns when the
    // trial ends.
    let trial_ends_at = sqlx::query_scalar!(
        r#"
        UPDATE "organizationSubscription"
        SET "trialEndsAt" = now() + INTERVAL '5 days', "stripeCustomerId" = NULL
        RETURNING "trialEndsAt"
        "#
    )
    .fetch_one(&db)
    .await
    .unwrap();

    // Sorted by name: "Free", then "Locked" (open here, because of the trial).
    let owners = list(&owner).await;
    assert_eq!(owners.new_organization_access, NewOrganizationAccess::NeedsPayment);
    assert_eq!((owners.organizations[0].locks_at, owners.organizations[0].locks_at_reason), (None, None));
    let with_trial = &owners.organizations[1];
    assert_eq!((with_trial.locks_at, with_trial.locks_at_reason), (trial_ends_at, Some(LocksAtReason::Trial)));

    // A member doesn't learn that it will lock.
    let leads = list(&lead).await;
    assert_eq!(leads.new_organization_access, NewOrganizationAccess::Trial);
    assert_eq!((leads.organizations[0].locks_at, leads.organizations[0].locks_at_reason), (None, None));

    transfer_organization_ownership(&state, &owner, LOCKED, &lead).await.unwrap();

    // The new owner gets the rest of the time, and still has their own trial for another organization.
    let leads = list(&lead).await;
    assert_eq!(leads.new_organization_access, NewOrganizationAccess::Trial);
    let received = &leads.organizations[0];
    assert_eq!((received.locks_at, received.locks_at_reason), (trial_ends_at, Some(LocksAtReason::PreviousOwner)));

    // The old owner is a member now, and giving the organization away doesn't give their trial back.
    let owners = list(&owner).await;
    assert_eq!(owners.new_organization_access, NewOrganizationAccess::NeedsPayment);
    assert_eq!((owners.organizations[1].locks_at, owners.organizations[1].locks_at_reason), (None, None));

    // Nobody paid meanwhile, so if they get it back, it is their free trial again.
    transfer_organization_ownership(&state, &lead, LOCKED, &owner).await.unwrap();
    let returned = &list(&owner).await.organizations[1];
    assert_eq!((returned.locks_at, returned.locks_at_reason), (trial_ends_at, Some(LocksAtReason::Trial)));
}

async fn jobs(db: &PgPool) -> i64 {
    // Counts the waiting jobs that sync the locked organization's subscription. Changes nothing.
    sqlx::query_scalar!(
        r#"
        SELECT COUNT(*) AS "count!"
        FROM "job"
        WHERE "jobType" = 'sync_organization_subscription'
            AND "payload" = '{"organizationId": "00000000-0000-0000-0000-000000000001", "stripeCustomerId": "cus_1"}'
        "#
    )
    .fetch_one(db)
    .await
    .unwrap()
}

fn test_state(db: PgPool) -> AppState {
    AppState {
        jobs: JobQueue::new(db.clone()),
        db,
        jwks: JwksCache::new("http://127.0.0.1:1".into()),
        ratelimit_cache: Default::default(),
        background_queue: BackgroundQueue::new(tokio::sync::mpsc::channel(1).0),
        r2: None,
        resend: resend_rs::Resend::new("re_test"),
        resend_from_email: "test@example.test".into(),
        stripe: None,
        rust_api_secret: "test-rust-api-secret-at-least-32-chars".into(),
    }
}

/// Two organizations of "owner": "Locked", whose trial ended yesterday (its owner opened Stripe's payment
/// page but never paid), and "Free". "lead" is in "Locked" and leads its only
/// team. "outsider" is in neither, but has an invitation to "Locked".
async fn locked_test_pool() -> PgPool {
    dotenvy::dotenv().ok();
    let database_url = std::env::var("DATABASE_URL").unwrap();
    PgPoolOptions::new()
        .max_connections(1)
        .after_connect(|connection, _| {
            Box::pin(async move {
                // Creates empty temporary copies of the tables, which hide the real ones on this connection, and fills
                // them with the organizations described above. Returns nothing.
                sqlx::raw_sql(
                    r#"
                    CREATE TEMP TABLE "job" (LIKE public."job" INCLUDING ALL);
                    CREATE TEMP TABLE "user" (LIKE public."user" INCLUDING ALL);
                    CREATE TEMP TABLE "organization" (LIKE public."organization" INCLUDING ALL);
                    CREATE TEMP TABLE "organizationRole" (LIKE public."organizationRole" INCLUDING ALL);
                    CREATE TEMP TABLE "organizationRolePermission" (LIKE public."organizationRolePermission" INCLUDING ALL);
                    CREATE TEMP TABLE "organizationMember" (LIKE public."organizationMember" INCLUDING ALL);
                    CREATE TEMP TABLE "organizationInvitation" (LIKE public."organizationInvitation" INCLUDING ALL);
                    CREATE TEMP TABLE "organizationJoinRequest" (LIKE public."organizationJoinRequest" INCLUDING ALL);
                    CREATE TEMP TABLE "organizationSubscription" (LIKE public."organizationSubscription" INCLUDING ALL);
                    CREATE TEMP TABLE "team" (LIKE public."team" INCLUDING ALL);
                    CREATE TEMP TABLE "teamMember" (LIKE public."teamMember" INCLUDING ALL);
                    CREATE TEMP TABLE "saleField" (LIKE public."saleField" INCLUDING ALL);

                    INSERT INTO pg_temp."user" ("id", "name", "email", "emailVerified", "createdAt", "updatedAt")
                    SELECT id, id, id || '@example.test', true, now(), now()
                    FROM unnest(ARRAY['owner', 'lead', 'outsider']) AS id;

                    INSERT INTO pg_temp."organization" ("id", "name", "slug", "isFree", "joinCode")
                    VALUES
                        ('00000000-0000-0000-0000-000000000001', 'Locked', 'locked', false, 'K7QM4XPA'),
                        ('00000000-0000-0000-0000-000000000002', 'Free', 'free', true, 'K7QM4XPB');

                    INSERT INTO pg_temp."organizationSubscription"
                        ("organizationId", "trialUserId", "trialEndsAt", "trialEndsAtSource", "stripeCustomerId")
                    VALUES ('00000000-0000-0000-0000-000000000001', 'owner', now() - INTERVAL '1 day', 'trial', 'cus_1');

                    INSERT INTO pg_temp."organizationRole" ("id", "organizationId", "name", "isOwner", "isDefault")
                    VALUES
                        ('00000000-0000-0000-0000-000000000011', '00000000-0000-0000-0000-000000000001', 'Owner', true, false),
                        ('00000000-0000-0000-0000-000000000012', '00000000-0000-0000-0000-000000000001', 'Member', false, true),
                        ('00000000-0000-0000-0000-000000000021', '00000000-0000-0000-0000-000000000002', 'Owner', true, false);

                    INSERT INTO pg_temp."organizationMember" ("organizationId", "userId", "roleId")
                    VALUES
                        ('00000000-0000-0000-0000-000000000001', 'owner', '00000000-0000-0000-0000-000000000011'),
                        ('00000000-0000-0000-0000-000000000001', 'lead', '00000000-0000-0000-0000-000000000012'),
                        ('00000000-0000-0000-0000-000000000002', 'owner', '00000000-0000-0000-0000-000000000021');

                    INSERT INTO pg_temp."team" ("id", "organizationId", "name", "creatorId", "leadId")
                    VALUES ('00000000-0000-0000-0000-000000000004', '00000000-0000-0000-0000-000000000001', 'Team', 'owner', 'lead');

                    INSERT INTO pg_temp."teamMember" ("teamId", "organizationId", "userId")
                    VALUES ('00000000-0000-0000-0000-000000000004', '00000000-0000-0000-0000-000000000001', 'lead');

                    INSERT INTO pg_temp."organizationInvitation" ("id", "organizationId", "email", "invitedBy", "expiresAt")
                    VALUES ('00000000-0000-0000-0000-000000000009', '00000000-0000-0000-0000-000000000001',
                            'outsider@example.test', 'owner', now() + INTERVAL '1 day');
                    "#,
                )
                .execute(connection)
                .await?;
                Ok(())
            })
        })
        .connect(&database_url)
        .await
        .unwrap()
}
