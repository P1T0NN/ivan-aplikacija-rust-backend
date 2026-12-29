// Starting a payment and managing it afterwards, against a fake Stripe that runs inside the test. The real Stripe is never called, and every table
// used here is a TEMP copy on the test's only connection, so the real tables are never read or changed.
use std::{
    collections::HashMap,
    net::Ipv4Addr,
    sync::{Arc, Mutex},
};

use axum::{Form, Json, Router, extract::State, routing::{get, post}};
use chrono::Utc;
use rust_starting_template::{
    env_config::StripeConfig,
    features::{
        organizations::organizations_errors::OrganizationError,
        stripe::stripe_client::StripeClient,
        subscriptions::{
            mutations::{
                create_billing_portal_session::create_billing_portal_session,
                create_checkout_session::create_checkout_session,
            },
            subscriptions_errors::SubscriptionError,
        },
        user::user_types::UserId,
    },
};
use serde_json::{Value, json};
use sqlx::{PgPool, postgres::PgPoolOptions};
use tokio::net::TcpListener;
use uuid::Uuid;

const UNPAID: Uuid = Uuid::from_u128(1);
const FREE: Uuid = Uuid::from_u128(2);
const IN_TRIAL: Uuid = Uuid::from_u128(3);

/// What the fake Stripe has, and the payment pages it was asked to create.
#[derive(Clone, Default)]
struct FakeStripe {
    subscriptions: Arc<Mutex<Vec<Value>>>,
    created_sessions: Arc<Mutex<Vec<HashMap<String, String>>>>,
}

#[tokio::test]
async fn owner_gets_one_payment_page_and_can_not_pay_twice() {
    let (fake, stripe) = start_fake_stripe().await;
    let db = checkout_test_pool().await;
    let checkout = async |user: &str, organization_id| {
        create_checkout_session(&db, Some(&stripe), true, &UserId(user.into()), organization_id).await
    };

    // The first click creates the customer and the payment page.
    let url = checkout("owner", UNPAID).await.unwrap();
    assert_eq!(url, "https://stripe.test/pay/1");
    let session = fake.created_sessions.lock().unwrap()[0].clone();
    assert_eq!(session["mode"], "subscription");
    assert_eq!(session["customer"], "cus_new");
    assert_eq!(session["line_items[0][price]"], "price_test");
    assert_eq!(session["subscription_data[metadata][organizationId]"], UNPAID.to_string());
    assert_eq!(session["success_url"], format!("http://website.test/organizations/{UNPAID}?payment=success"));
    assert!(!session.contains_key("subscription_data[trial_end]"), "without a trial, it is paid right away");

    // The second click gets the same page, not a second one that could also be paid.
    assert_eq!(checkout("owner", UNPAID).await.unwrap(), url);
    assert_eq!(fake.created_sessions.lock().unwrap().len(), 1);

    // Stripe already has a running subscription, even though our database doesn't know about it yet.
    fake.subscriptions.lock().unwrap().push(json!({
        "id": "sub_1", "status": "active", "created": 100, "cancel_at": null, "cancel_at_period_end": false,
        "items": { "data": [{ "current_period_end": 1_900_000_000 }] },
    }));
    assert!(matches!(checkout("owner", UNPAID).await, Err(SubscriptionError::AlreadySubscribed)));
}

#[tokio::test]
async fn paying_during_the_trial_starts_when_the_trial_ends() {
    let (fake, stripe) = start_fake_stripe().await;
    let db = checkout_test_pool().await;

    create_checkout_session(&db, Some(&stripe), true, &UserId("owner".into()), IN_TRIAL).await.unwrap();

    // The trial has one hour left, but Stripe needs at least 48.
    let trial_end: i64 = fake.created_sessions.lock().unwrap()[0]["subscription_data[trial_end]"].parse().unwrap();
    let hours_left = (trial_end - Utc::now().timestamp()) as f64 / 3600.0;
    assert!((48.0..=49.0).contains(&hours_left), "{hours_left} hours");
}

#[tokio::test]
async fn payment_is_refused_when_it_makes_no_sense() {
    let (fake, stripe) = start_fake_stripe().await;
    let db = checkout_test_pool().await;
    let owner = UserId("owner".into());

    let free = create_checkout_session(&db, Some(&stripe), true, &owner, FREE).await;
    assert!(matches!(free, Err(SubscriptionError::OrganizationIsFree)));

    let turned_off = create_checkout_session(&db, Some(&stripe), false, &owner, UNPAID).await;
    assert!(matches!(turned_off, Err(SubscriptionError::PaymentsDisabled)));

    let member = create_checkout_session(&db, Some(&stripe), true, &UserId("member".into()), UNPAID).await;
    assert!(matches!(member, Err(SubscriptionError::Organization(OrganizationError::InsufficientRole))));

    assert!(fake.created_sessions.lock().unwrap().is_empty());
}

#[tokio::test]
async fn only_an_owner_who_started_paying_can_manage_it() {
    let (_fake, stripe) = start_fake_stripe().await;
    let db = checkout_test_pool().await;
    let owner = UserId("owner".into());
    let portal = async |user: &UserId| create_billing_portal_session(&db, Some(&stripe), user, UNPAID).await;

    assert!(matches!(portal(&owner).await, Err(SubscriptionError::NoSubscription)));

    // Opening the payment page creates the customer.
    create_checkout_session(&db, Some(&stripe), true, &owner, UNPAID).await.unwrap();

    let url = portal(&owner).await.unwrap();
    assert_eq!(url, format!("https://stripe.test/portal/cus_new?back=http://website.test/organizations/{UNPAID}"));

    let member = portal(&UserId("member".into())).await;
    assert!(matches!(member, Err(SubscriptionError::Organization(OrganizationError::InsufficientRole))));

    let not_set_up = create_billing_portal_session(&db, None, &owner, UNPAID).await;
    assert!(matches!(not_set_up, Err(SubscriptionError::PaymentsDisabled)));
}

async fn start_fake_stripe() -> (FakeStripe, StripeClient) {
    let fake = FakeStripe::default();
    let app = Router::new()
        .route("/v1/customers", post(|| async { Json(json!({ "id": "cus_new" })) }))
        .route(
            "/v1/subscriptions",
            get(|State(fake): State<FakeStripe>| async move {
                Json(json!({ "data": *fake.subscriptions.lock().unwrap() }))
            }),
        )
        .route(
            "/v1/checkout/sessions",
            get(|State(fake): State<FakeStripe>| async move {
                let count = fake.created_sessions.lock().unwrap().len();
                let open: Vec<Value> = (1..=count).map(session_json).collect();
                Json(json!({ "data": open }))
            })
            .post(|State(fake): State<FakeStripe>, Form(form): Form<HashMap<String, String>>| async move {
                let mut sessions = fake.created_sessions.lock().unwrap();
                sessions.push(form);
                Json(session_json(sessions.len()))
            }),
        )
        .route(
            "/v1/billing_portal/sessions",
            post(|Form(form): Form<HashMap<String, String>>| async move {
                let url = format!("https://stripe.test/portal/{}?back={}", form["customer"], form["return_url"]);
                Json(json!({ "url": url }))
            }),
        )
        .with_state(fake.clone());

    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap(); // Port 0 selects an unused port.
    let api_url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

    let mut stripe = StripeClient::new(StripeConfig {
        secret_key: "sk_test_fake".into(),
        webhook_secret: "whsec_fake".into(),
        price_id: "price_test".into(),
        redirect_url: "http://website.test".into(),
    });
    stripe.api_url = api_url;

    (fake, stripe)
}

fn session_json(number: usize) -> Value {
    json!({ "id": format!("cs_{number}"), "url": format!("https://stripe.test/pay/{number}") })
}

/// Three organizations of "owner": one unpaid (with "member" in it), one free, and one with an hour of its trial left.
async fn checkout_test_pool() -> PgPool {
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
                    CREATE TEMP TABLE "user" (LIKE public."user" INCLUDING ALL);
                    CREATE TEMP TABLE "organization" (LIKE public."organization" INCLUDING ALL);
                    CREATE TEMP TABLE "organizationRole" (LIKE public."organizationRole" INCLUDING ALL);
                    CREATE TEMP TABLE "organizationRolePermission" (LIKE public."organizationRolePermission" INCLUDING ALL);
                    CREATE TEMP TABLE "organizationMember" (LIKE public."organizationMember" INCLUDING ALL);
                    CREATE TEMP TABLE "organizationSubscription" (LIKE public."organizationSubscription" INCLUDING ALL);

                    INSERT INTO pg_temp."user" ("id", "name", "email", "emailVerified", "createdAt", "updatedAt")
                    SELECT id, id, id || '@example.test', true, now(), now()
                    FROM unnest(ARRAY['owner', 'member']) AS id;

                    INSERT INTO pg_temp."organization" ("id", "name", "slug", "isFree")
                    VALUES
                        ('00000000-0000-0000-0000-000000000001', 'Unpaid', 'unpaid', false),
                        ('00000000-0000-0000-0000-000000000002', 'Free', 'free', true),
                        ('00000000-0000-0000-0000-000000000003', 'Trial', 'trial', false);

                    -- Every organization gets an owner role with the id "1" + its own, and "owner" in it.
                    INSERT INTO pg_temp."organizationRole" ("id", "organizationId", "name", "isOwner", "isDefault")
                    SELECT overlay("id"::text placing '1' from 1 for 1)::uuid, "id", 'Owner', true, false
                    FROM pg_temp."organization";

                    INSERT INTO pg_temp."organizationMember" ("organizationId", "userId", "roleId")
                    SELECT "organizationId", 'owner', "id" FROM pg_temp."organizationRole";

                    INSERT INTO pg_temp."organizationRole" ("id", "organizationId", "name", "isOwner", "isDefault")
                    VALUES ('20000000-0000-0000-0000-000000000001', '00000000-0000-0000-0000-000000000001', 'Member', false, true);

                    INSERT INTO pg_temp."organizationMember" ("organizationId", "userId", "roleId")
                    VALUES ('00000000-0000-0000-0000-000000000001', 'member', '20000000-0000-0000-0000-000000000001');

                    INSERT INTO pg_temp."organizationSubscription" ("organizationId", "trialUserId", "trialEndsAt", "trialEndsAtSource")
                    VALUES ('00000000-0000-0000-0000-000000000003', 'owner', now() + INTERVAL '1 hour', 'trial');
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
