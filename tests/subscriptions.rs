use chrono::{DateTime, TimeDelta, Utc};
use rust_starting_template::features::{
    organizations::{
        mutations::create_organization::create_organization, organizations_errors::OrganizationError,
        organizations_config::SUBSCRIPTION_PAYMENTS_ENABLED, organizations_types::OrganizationCurrency,
    },
    stripe::stripe_types::SubscriptionStatus,
    subscriptions::{
        helpers::{
            get_new_organization_access::get_new_organization_access,
            get_organization_subscription::get_organization_subscription,
        },
        queries::fetch_organization_subscription::fetch_organization_subscription,
        subscriptions_errors::SubscriptionError,
        subscriptions_types::{LockReason, LocksAtReason, NewOrganizationAccess, OrganizationSubscription},
        utils::get_subscription_access::get_subscription_access,
    },
    user::user_types::UserId,
};
use serde_json::json;
use sqlx::{PgPool, postgres::PgPoolOptions};
use uuid::Uuid;

const ORGANIZATION: Uuid = Uuid::from_u128(1);

/// An organization that has to pay, without a trial and without a subscription.
fn unpaid() -> OrganizationSubscription {
    OrganizationSubscription {
        organization_id: ORGANIZATION,
        is_free: false,
        trial_ends_at: None,
        is_owners_trial: false,
        stripe_customer_id: None,
        stripe_subscription_id: None,
        status: None,
        current_period_end: None,
        past_due_since: None,
        cancel_at_period_end: false,
    }
}

#[test]
fn organization_is_open_or_locked_by_the_rules() {
    let now: DateTime<Utc> = "2026-12-28T12:00:00Z".parse().unwrap();
    let days = |days: i64| Some(now + TimeDelta::days(days));
    let with_status = |status| OrganizationSubscription { status: Some(status), ..unpaid() };

    // (what it is, the organization, why it is locked, when it will lock and why)
    let cases = [
        ("free", OrganizationSubscription { is_free: true, ..unpaid() }, None, None, None),
        ("never paid", unpaid(), Some(LockReason::PaymentNeeded), None, None),
        (
            "trial running",
            OrganizationSubscription { trial_ends_at: days(5), is_owners_trial: true, ..unpaid() },
            None,
            days(5),
            Some(LocksAtReason::Trial),
        ),
        (
            "time left from a previous owner",
            OrganizationSubscription { trial_ends_at: days(5), ..unpaid() },
            None,
            days(5),
            Some(LocksAtReason::PreviousOwner),
        ),
        (
            "first payment failed during the trial",
            OrganizationSubscription {
                trial_ends_at: days(5),
                is_owners_trial: true,
                ..with_status(SubscriptionStatus::Incomplete)
            },
            None,
            days(5),
            Some(LocksAtReason::Trial),
        ),
        ("trial over", OrganizationSubscription { trial_ends_at: days(-1), ..unpaid() }, Some(LockReason::TrialEnded), None, None),
        ("trial ends right now", OrganizationSubscription { trial_ends_at: days(0), ..unpaid() }, Some(LockReason::TrialEnded), None, None),
        (
            "paid after the trial",
            OrganizationSubscription { trial_ends_at: days(-1), ..with_status(SubscriptionStatus::Active) },
            None,
            None,
            None,
        ),
        (
            "paid during the trial",
            OrganizationSubscription { trial_ends_at: days(5), ..with_status(SubscriptionStatus::Trialing) },
            None,
            None,
            None,
        ),
        (
            "cancelled, but paid until the end of the month",
            OrganizationSubscription {
                cancel_at_period_end: true,
                current_period_end: days(10),
                ..with_status(SubscriptionStatus::Active)
            },
            None,
            days(10),
            Some(LocksAtReason::SubscriptionCancelled),
        ),
        (
            "payment failed yesterday",
            OrganizationSubscription { past_due_since: days(-1), ..with_status(SubscriptionStatus::PastDue) },
            None,
            days(2),
            Some(LocksAtReason::PaymentPastDue),
        ),
        (
            "payment failed three days ago",
            OrganizationSubscription { past_due_since: days(-3), ..with_status(SubscriptionStatus::PastDue) },
            Some(LockReason::PaymentPastDue),
            None,
            None,
        ),
        ("Stripe gave up", with_status(SubscriptionStatus::Unpaid), Some(LockReason::PaymentPastDue), None, None),
        ("ended", with_status(SubscriptionStatus::Canceled), Some(LockReason::SubscriptionEnded), None, None),
        ("first payment failed", with_status(SubscriptionStatus::Incomplete), Some(LockReason::PaymentNeeded), None, None),
    ];

    for (name, subscription, lock_reason, locks_at, locks_at_reason) in cases {
        let access = get_subscription_access(&subscription, true, now);
        assert_eq!((access.lock_reason, access.locks_at), (lock_reason, locks_at), "{name}");
        assert_eq!(access.locks_at_reason, locks_at_reason, "{name}");

        // With payments off, every one of them is open.
        let access = get_subscription_access(&subscription, false, now);
        assert_eq!((access.lock_reason, access.locks_at), (None, None), "{name}, payments off");
        assert_eq!(access.locks_at_reason, None, "{name}, payments off");
    }
}

#[tokio::test]
async fn only_the_owner_sees_the_details() {
    let db = subscription_test_pool().await;
    let fetch = async |user: &str| fetch_organization_subscription(&db, &UserId(user.into()), ORGANIZATION).await;

    // Read from the JSON, so the names the app uses are checked too.
    let owner = serde_json::to_value(fetch("owner").await.unwrap()).unwrap();
    assert_eq!(owner["details"]["isFree"], false);
    assert_eq!(owner["details"]["status"], "past_due");
    assert_eq!(owner["details"]["cancelAtPeriodEnd"], false);
    let locks_at_reason = if SUBSCRIPTION_PAYMENTS_ENABLED { json!("payment_past_due") } else { json!(null) };
    assert_eq!(owner["details"].get("locksAtReason"), Some(&locks_at_reason));
    assert!(!owner.to_string().contains("_test"), "the Stripe ids should never be sent");

    let member = serde_json::to_value(fetch("member").await.unwrap()).unwrap();
    assert!(member["details"].is_null());
    assert!(member["isLocked"].is_boolean());

    let outsider = fetch("outsider").await;
    assert!(matches!(outsider, Err(SubscriptionError::Organization(OrganizationError::NotAMember))));
}

#[tokio::test]
async fn only_the_first_organization_of_a_user_gets_the_trial() {
    let db = subscription_test_pool().await;

    // (who creates it, are payments on, what they are told before, is it free, does it get the trial, does it need
    // payment), in this order.
    let cases = [
        ("ana", false, NewOrganizationAccess::Free, true, false, false), // Payments off: free, and it doesn't use up the trial.
        ("ana", true, NewOrganizationAccess::Trial, false, true, false), // Ana's first one with payments on.
        ("ana", true, NewOrganizationAccess::NeedsPayment, false, false, true), // Her second one.
        ("marko", true, NewOrganizationAccess::Trial, false, true, false), // Another user has their own trial.
    ];

    for (index, (user, payments_enabled, told_before, is_free, gets_trial, needs_payment)) in
        cases.into_iter().enumerate()
    {
        let access_before = get_new_organization_access(&db, &UserId(user.into()), payments_enabled).await.unwrap();
        assert_eq!(access_before, told_before, "case {index}");

        let created = create_organization(
            &db,
            UserId(user.into()),
            "Test".into(),
            OrganizationCurrency::Eur,
            chrono_tz::Europe::Paris,
            payments_enabled,
        )
        .await
        .unwrap();
        let subscription = get_organization_subscription(&db, created.organization_id).await.unwrap();
        let days_left = subscription.trial_ends_at.map(|ends_at| (ends_at - Utc::now()).num_hours() / 24);

        assert_eq!(created.needs_payment, needs_payment, "case {index}");
        assert_eq!(created.trial_ends_at, subscription.trial_ends_at, "case {index}");
        assert_eq!(subscription.is_free, is_free, "case {index}");
        // 14 days minus a moment: 13 whole days are left.
        assert_eq!(days_left, gets_trial.then_some(13), "case {index}");

        // The same rule that will lock it: only the one that needs payment is locked.
        let access = get_subscription_access(&subscription, payments_enabled, Utc::now());
        assert_eq!(access.lock_reason, needs_payment.then_some(LockReason::PaymentNeeded), "case {index}");
        assert_eq!(access.locks_at_reason, gets_trial.then_some(LocksAtReason::Trial), "case {index}");
    }
}

/// One organization with "owner" and "member", whose last payment failed. "outsider" is not in it.
async fn subscription_test_pool() -> PgPool {
    dotenvy::dotenv().ok();
    let database_url = std::env::var("DATABASE_URL").unwrap();
    PgPoolOptions::new()
        .max_connections(1)
        .after_connect(|connection, _| {
            Box::pin(async move {
                // Creates empty temporary copies of the tables, which hide the real ones on this connection, and fills
                // them with the organization described above. Returns nothing.
                sqlx::raw_sql(
                    r#"
                    CREATE TEMP TABLE "organization" (LIKE public."organization" INCLUDING ALL);
                    CREATE TEMP TABLE "organizationRole" (LIKE public."organizationRole" INCLUDING ALL);
                    CREATE TEMP TABLE "organizationRolePermission" (LIKE public."organizationRolePermission" INCLUDING ALL);
                    CREATE TEMP TABLE "organizationMember" (LIKE public."organizationMember" INCLUDING ALL);
                    CREATE TEMP TABLE "leaderboard" (LIKE public."leaderboard" INCLUDING ALL);
                    CREATE TEMP TABLE "organizationSubscription" (LIKE public."organizationSubscription" INCLUDING ALL);

                    INSERT INTO pg_temp."organization" ("id", "name", "slug", "isFree")
                    VALUES ('00000000-0000-0000-0000-000000000001', 'Test', 'test', false);

                    INSERT INTO pg_temp."organizationRole" ("id", "organizationId", "name", "isOwner", "isDefault")
                    VALUES
                        ('00000000-0000-0000-0000-000000000002', '00000000-0000-0000-0000-000000000001', 'Owner', true, false),
                        ('00000000-0000-0000-0000-000000000003', '00000000-0000-0000-0000-000000000001', 'Member', false, true);

                    INSERT INTO pg_temp."organizationMember" ("organizationId", "userId", "roleId")
                    VALUES
                        ('00000000-0000-0000-0000-000000000001', 'owner', '00000000-0000-0000-0000-000000000002'),
                        ('00000000-0000-0000-0000-000000000001', 'member', '00000000-0000-0000-0000-000000000003');

                    INSERT INTO pg_temp."organizationSubscription"
                        ("organizationId", "stripeCustomerId", "stripeSubscriptionId", "status", "pastDueSince")
                    VALUES ('00000000-0000-0000-0000-000000000001', 'cus_test', 'sub_test', 'past_due', now());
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
