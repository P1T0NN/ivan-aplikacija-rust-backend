// Saving what Stripe says, against a fake Stripe that runs inside the test. The real Stripe is never called, and the
// tables are TEMP copies on the test's only connection, so the real tables are never read or changed.
use std::{
    collections::HashMap,
    net::Ipv4Addr,
    sync::{Arc, Mutex},
};

use axum::{
    Form, Json, Router,
    extract::Path,
    routing::{get, post},
};
use rust_starting_template::{
    env_config::StripeConfig,
    features::{
        stripe::{stripe_client::StripeClient, stripe_types::SubscriptionStatus},
        subscriptions::{
            helpers::sync_organization_subscription::sync_organization_subscription,
            subscriptions_types::SyncOrganizationSubscriptionJob,
        },
    },
};
use serde_json::{Value, json};
use sqlx::{PgConnection, Postgres, pool::PoolConnection, postgres::PgPoolOptions};
use tokio::net::TcpListener;
use uuid::Uuid;

const ORGANIZATION: Uuid = Uuid::from_u128(1);

#[tokio::test]
async fn saves_what_stripe_says_and_remembers_the_first_failed_payment() {
    let subscriptions = Arc::new(Mutex::new(Vec::<Value>::new()));
    let stripe = start_fake_stripe(subscriptions.clone()).await;
    let set = |list: Vec<Value>| *subscriptions.lock().unwrap() = list;

    let mut connection = sync_test_connection().await;

    // Nobody paid yet, and an organization without a row: nothing to do.
    sync_organization_subscription(&mut connection, &stripe, &job(ORGANIZATION)).await.unwrap();
    sync_organization_subscription(&mut connection, &stripe, &job(Uuid::from_u128(2))).await.unwrap();
    assert_eq!(read_status(&mut connection).await, (None, false, false));

    // The running subscription counts, not the newer one that ended.
    set(vec![subscription("sub_ended", "canceled", 200), subscription("sub_1", "active", 100)]);
    sync_organization_subscription(&mut connection, &stripe, &job(ORGANIZATION)).await.unwrap();
    assert_eq!(read_status(&mut connection).await, (Some(SubscriptionStatus::Active), false, false));

    // A payment fails.
    set(vec![subscription("sub_1", "past_due", 100)]);
    sync_organization_subscription(&mut connection, &stripe, &job(ORGANIZATION)).await.unwrap();
    assert_eq!(read_status(&mut connection).await, (Some(SubscriptionStatus::PastDue), true, false));

    // Pretends it failed two days ago. Changes the one row, returns nothing.
    sqlx::query!(r#"UPDATE "organizationSubscription" SET "pastDueSince" = now() - INTERVAL '2 days'"#)
        .execute(&mut *connection)
        .await
        .unwrap();

    // The next try fails too: the two days are not forgotten.
    sync_organization_subscription(&mut connection, &stripe, &job(ORGANIZATION)).await.unwrap();
    // Reads if the saved time is still the old one. Changes nothing.
    let kept = sqlx::query_scalar!(
        r#"SELECT "pastDueSince" < now() - INTERVAL '1 day' AS "kept!" FROM "organizationSubscription""#
    )
    .fetch_one(&mut *connection)
    .await
    .unwrap();
    assert!(kept);

    // It is paid after all, and then cancelled at the end of the month. Stripe can say that with a date (cancel_at).
    let mut cancelled = subscription("sub_1", "active", 100);
    cancelled["cancel_at"] = cancelled["items"]["data"][0]["current_period_end"].clone();
    set(vec![cancelled]);
    sync_organization_subscription(&mut connection, &stripe, &job(ORGANIZATION)).await.unwrap();
    assert_eq!(read_status(&mut connection).await, (Some(SubscriptionStatus::Active), false, true));
}

#[tokio::test]
async fn archiving_stops_the_payments_and_restoring_resumes_them() {
    let subscriptions = Arc::new(Mutex::new(vec![subscription("sub_1", "active", 100)]));
    let stripe = start_fake_stripe(subscriptions.clone()).await;
    let set = |list: Vec<Value>| *subscriptions.lock().unwrap() = list;
    let in_stripe = || subscriptions.lock().unwrap()[0].clone();
    let mut connection = sync_test_connection().await;

    // Archived: cancelled at the end of the month. Running it again changes nothing.
    set_archived(&mut connection, true).await;
    for _ in 0..2 {
        sync_organization_subscription(&mut connection, &stripe, &job(ORGANIZATION)).await.unwrap();
        assert_eq!(in_stripe()["cancel_at_period_end"], true);
        assert_eq!(in_stripe()["changes"], 1);
        assert_eq!(read_status(&mut connection).await, (Some(SubscriptionStatus::Active), false, true));
    }

    // Restored: the payments go on.
    set_archived(&mut connection, false).await;
    sync_organization_subscription(&mut connection, &stripe, &job(ORGANIZATION)).await.unwrap();
    assert_eq!(in_stripe()["cancel_at_period_end"], false);
    assert_eq!(in_stripe()["metadata"], json!({}));
    assert_eq!(read_status(&mut connection).await, (Some(SubscriptionStatus::Active), false, false));

    // The owner cancelled it themselves before archiving: restoring must not start the payments again.
    let mut cancelled_by_owner = subscription("sub_1", "active", 100);
    cancelled_by_owner["cancel_at_period_end"] = json!(true);
    set(vec![cancelled_by_owner]);
    for is_archived in [true, false] {
        set_archived(&mut connection, is_archived).await;
        sync_organization_subscription(&mut connection, &stripe, &job(ORGANIZATION)).await.unwrap();
        assert_eq!(in_stripe()["cancel_at_period_end"], true);
    }

    // A payment had failed: cancelled right away, so Stripe stops trying the card.
    set(vec![subscription("sub_1", "past_due", 100)]);
    set_archived(&mut connection, true).await;
    sync_organization_subscription(&mut connection, &stripe, &job(ORGANIZATION)).await.unwrap();
    assert_eq!(read_status(&mut connection).await, (Some(SubscriptionStatus::Canceled), false, false));

    // Deleted for good before the job could run: the payments still stop.
    set(vec![subscription("sub_1", "active", 100)]);
    sync_organization_subscription(&mut connection, &stripe, &job(Uuid::from_u128(3))).await.unwrap();
    assert_eq!(in_stripe()["cancel_at_period_end"], true);
}

#[tokio::test]
async fn previous_owner_is_not_charged_again_and_the_paid_month_is_kept() {
    let subscriptions = Arc::new(Mutex::new(vec![subscription("sub_1", "active", 100)]));
    let stripe = start_fake_stripe(subscriptions.clone()).await;
    let mut connection = sync_test_connection().await;

    // The new owner already has their own customer. Changes the one row, returns nothing.
    sqlx::query!(r#"UPDATE "organizationSubscription" SET "stripeCustomerId" = 'cus_new_owner'"#)
        .execute(&mut *connection)
        .await
        .unwrap();

    // This job is about "cus_1", the previous owner.
    sync_organization_subscription(&mut connection, &stripe, &job(ORGANIZATION)).await.unwrap();
    assert_eq!(subscriptions.lock().unwrap()[0]["cancel_at_period_end"], true);

    // Their subscription is not saved as the organization's, only the time they paid for.
    assert_eq!(read_status(&mut connection).await, (None, false, false));
    // Reads until when the organization stays open, and where that time comes from (as text). Changes nothing.
    let open = sqlx::query!(
        r#"
        SELECT "trialEndsAt" AS "until", "trialEndsAtSource"::text AS "source"
        FROM "organizationSubscription"
        "#
    )
    .fetch_one(&mut *connection)
    .await
    .unwrap();
    assert_eq!(open.until.unwrap().timestamp(), 1_900_000_000);
    assert_eq!(open.source.as_deref(), Some("previous_subscription"));
}

fn job(organization_id: Uuid) -> SyncOrganizationSubscriptionJob {
    SyncOrganizationSubscriptionJob { organization_id, stripe_customer_id: "cus_1".into() }
}

async fn set_archived(connection: &mut PgConnection, is_archived: bool) {
    // Archives or restores every organization in the temporary table. Returns nothing.
    sqlx::query!(r#"UPDATE "organization" SET "archivedAt" = CASE WHEN $1 THEN now() END"#, is_archived)
        .execute(connection)
        .await
        .unwrap();
}

/// One organization with a Stripe customer but no subscription, and a second one without either.
async fn sync_test_connection() -> PoolConnection<Postgres> {
    dotenvy::dotenv().ok();
    let database_url = std::env::var("DATABASE_URL").unwrap();
    let db = PgPoolOptions::new().max_connections(1).connect(&database_url).await.unwrap();
    let mut connection = db.acquire().await.unwrap();

    // Creates empty temporary copies of the tables, which hide the real ones on this connection, and fills them with the
    // organizations described above. Returns nothing.
    sqlx::raw_sql(
        r#"
        CREATE TEMP TABLE "organization" (LIKE public."organization" INCLUDING ALL);
        CREATE TEMP TABLE "organizationSubscription" (LIKE public."organizationSubscription" INCLUDING ALL);
        INSERT INTO pg_temp."organization" ("id", "name", "slug")
        VALUES
            ('00000000-0000-0000-0000-000000000001', 'Paid', 'paid'),
            ('00000000-0000-0000-0000-000000000002', 'Other', 'other');
        INSERT INTO pg_temp."organizationSubscription" ("organizationId", "stripeCustomerId")
        VALUES ('00000000-0000-0000-0000-000000000001', 'cus_1');
        "#,
    )
    .execute(&mut *connection)
    .await
    .unwrap();

    connection
}

/// The saved status, if "pastDueSince" is filled in, and "cancelAtPeriodEnd".
async fn read_status(connection: &mut PgConnection) -> (Option<SubscriptionStatus>, bool, bool) {
    // Reads the one row. Changes nothing.
    let row = sqlx::query!(
        r#"
        SELECT "status" AS "status?: SubscriptionStatus", "pastDueSince" IS NOT NULL AS "past_due!", "cancelAtPeriodEnd"
        FROM "organizationSubscription"
        "#
    )
    .fetch_one(connection)
    .await
    .unwrap();

    (row.status, row.past_due, row.cancelAtPeriodEnd)
}

fn subscription(id: &str, status: &str, created: i64) -> Value {
    json!({
        "id": id,
        "status": status,
        "created": created,
        "cancel_at": null,
        "cancel_at_period_end": false,
        "metadata": {},
        "changes": 0,
        "items": { "data": [{ "current_period_end": 1_900_000_000 }] },
    })
}

async fn start_fake_stripe(subscriptions: Arc<Mutex<Vec<Value>>>) -> StripeClient {
    let (updated, deleted) = (subscriptions.clone(), subscriptions.clone());
    let app = Router::new()
        .route(
            "/v1/subscriptions",
            get(move || async move { Json(json!({ "data": *subscriptions.lock().unwrap() })) }),
        )
        .route(
            "/v1/subscriptions/{id}",
            // Changes the subscription like Stripe does: an empty metadata value removes it. "changes" counts the calls.
            post(move |Path(id): Path<String>, Form(form): Form<HashMap<String, String>>| async move {
                let mut subscriptions = updated.lock().unwrap();
                let subscription = subscriptions.iter_mut().find(|subscription| subscription["id"] == id.as_str()).unwrap();
                subscription["cancel_at_period_end"] = json!(form["cancel_at_period_end"] == "true");
                subscription["metadata"] = match form["metadata[cancelledByArchive]"].as_str() {
                    "" => json!({}),
                    value => json!({ "cancelledByArchive": value }),
                };
                subscription["changes"] = json!(subscription["changes"].as_i64().unwrap() + 1);
                Json(subscription.clone())
            })
            .delete(move |Path(id): Path<String>| async move {
                let mut subscriptions = deleted.lock().unwrap();
                let subscription = subscriptions.iter_mut().find(|subscription| subscription["id"] == id.as_str()).unwrap();
                subscription["status"] = json!("canceled");
                Json(subscription.clone())
            }),
        );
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
    stripe
}
