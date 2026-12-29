// The webhook, with events signed by the test itself. The real Stripe is never called, and every table used here is a TEMP
// copy on the test's only connection, so the real tables are never read or changed.
use chrono::{DateTime, TimeDelta, Utc};
use hmac::{Hmac, KeyInit, Mac};
use rust_starting_template::{
    env_config::StripeConfig,
    features::{
        jobs::jobs_types::JobQueue,
        stripe::{
            stripe_client::StripeClient, stripe_errors::StripeError,
            utils::verify_stripe_signature::verify_stripe_signature,
        },
        subscriptions::{mutations::handle_stripe_event::handle_stripe_event, subscriptions_errors::SubscriptionError},
    },
};
use serde_json::json;
use sha2::Sha256;
use sqlx::postgres::PgPoolOptions;

const SECRET: &str = "whsec_test";

#[test]
fn only_a_recent_signature_that_fits_the_body_is_accepted() {
    let body = br#"{"id":"evt_1"}"#;
    // Made with Node's crypto module, so this doesn't only compare our code with itself.
    let good = "v1=51c7c18311f7b5dd9892e78d46e9e0b165479beb1c96fc16aeb60fd1bd076463";
    let signed_at = DateTime::from_timestamp(1_798_765_432, 0).unwrap();
    let is_accepted = |secret: &str, header: &str, body: &[u8], now| {
        verify_stripe_signature(secret, header, body, now).is_ok()
    };

    let header = format!("t=1798765432,{good}");
    assert!(is_accepted(SECRET, &header, body, signed_at));
    assert!(is_accepted(SECRET, &header, body, signed_at + TimeDelta::seconds(300)));
    // Two signatures, while the secret is being replaced, and parts we don't know.
    assert!(is_accepted(SECRET, &format!("t=1798765432,v1=00,{good},v0=11,secret=x"), body, signed_at));

    assert!(!is_accepted(SECRET, &header, body, signed_at + TimeDelta::seconds(301)), "too old");
    assert!(!is_accepted(SECRET, &header, br#"{"id":"evt_2"}"#, signed_at), "another body");
    assert!(!is_accepted("whsec_other", &header, body, signed_at), "another secret");
    assert!(!is_accepted(SECRET, &format!("t=1798765433,{good}"), body, signed_at), "another time");
    assert!(!is_accepted(SECRET, &header.replace("v1=", "v0="), body, signed_at), "v0 doesn't count");
    for header in ["", "nonsense", "t=1798765432", "t=soon,v1=00", good] {
        assert!(!is_accepted(SECRET, header, body, signed_at), "{header}");
    }
}

#[tokio::test]
async fn subscription_event_saves_a_job_for_its_organization() {
    dotenvy::dotenv().ok();
    let database_url = std::env::var("DATABASE_URL").unwrap();
    let db = PgPoolOptions::new()
        .max_connections(1)
        .after_connect(|connection, _| {
            Box::pin(async move {
                // Creates empty temporary copies of the tables, which hide the real ones on this connection, and one
                // organization with a Stripe customer. Returns nothing.
                sqlx::raw_sql(
                    r#"
                    CREATE TEMP TABLE "job" (LIKE public."job" INCLUDING ALL);
                    CREATE TEMP TABLE "organizationSubscription" (LIKE public."organizationSubscription" INCLUDING ALL);
                    INSERT INTO pg_temp."organizationSubscription" ("organizationId", "stripeCustomerId")
                    VALUES ('00000000-0000-0000-0000-000000000001', 'cus_1');
                    "#,
                )
                .execute(connection)
                .await?;
                Ok(())
            })
        })
        .connect(&database_url)
        .await
        .unwrap();
    let jobs = JobQueue::new(db.clone());
    let stripe = StripeClient::new(StripeConfig {
        secret_key: "sk_test_fake".into(),
        webhook_secret: SECRET.into(),
        price_id: "price_test".into(),
        redirect_url: "http://website.test".into(),
    });

    // Not about a subscription, a customer we don't know, and an object without a customer: accepted, but no job.
    for (event_type, object) in [
        ("invoice.paid", json!({ "customer": "cus_1" })),
        ("customer.subscription.updated", json!({ "customer": "cus_unknown" })),
        ("customer.subscription.updated", json!({})),
    ] {
        let body = json!({ "type": event_type, "data": { "object": object } }).to_string();
        handle_stripe_event(&db, &jobs, Some(&stripe), &sign(&body), body.as_bytes()).await.unwrap();
    }

    let body = json!({ "type": "customer.subscription.updated", "data": { "object": { "customer": "cus_1" } } }).to_string();

    let forged = handle_stripe_event(&db, &jobs, Some(&stripe), "t=1,v1=00", body.as_bytes()).await;
    assert!(matches!(forged, Err(SubscriptionError::Stripe(StripeError::InvalidSignature))));

    let not_set_up = handle_stripe_event(&db, &jobs, None, &sign(&body), body.as_bytes()).await;
    assert!(matches!(not_set_up, Err(SubscriptionError::PaymentsDisabled)));

    // The first one of all these that saves a job.
    handle_stripe_event(&db, &jobs, Some(&stripe), &sign(&body), body.as_bytes()).await.unwrap();

    // The customer of a previous owner: our own note says which organization it was for.
    let object = json!({ "customer": "cus_old", "metadata": { "organizationId": "00000000-0000-0000-0000-000000000001" } });
    let body = json!({ "type": "customer.subscription.created", "data": { "object": object } }).to_string();
    handle_stripe_event(&db, &jobs, Some(&stripe), &sign(&body), body.as_bytes()).await.unwrap();

    // Reads the type and payload of every job, "cus_1" before "cus_old". Changes nothing.
    let saved = sqlx::query!(r#"SELECT "jobType" AS job_type, "payload" FROM "job" ORDER BY "payload"->>'stripeCustomerId'"#)
        .fetch_all(&db).await.unwrap();
    assert_eq!(saved.len(), 2);
    assert_eq!(saved[1].payload["stripeCustomerId"], "cus_old");
    assert_eq!(saved[0].job_type, "sync_organization_subscription");
    assert_eq!(saved[0].payload, json!({ "organizationId": "00000000-0000-0000-0000-000000000001", "stripeCustomerId": "cus_1" }));
}

/// The "Stripe-Signature" header Stripe would send with this body right now.
fn sign(body: &str) -> String {
    let timestamp = Utc::now().timestamp();
    let mut mac = Hmac::<Sha256>::new_from_slice(SECRET.as_bytes()).unwrap();
    mac.update(format!("{timestamp}.{body}").as_bytes());
    let signature: String = mac.finalize().into_bytes().iter().map(|byte| format!("{byte:02x}")).collect();

    format!("t={timestamp},v1={signature}")
}
