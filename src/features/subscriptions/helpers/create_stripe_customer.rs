use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    clock::clock_utils::clock_now,
    features::{
        organizations::organizations_errors::OrganizationError,
        stripe::{stripe_client::StripeClient, stripe_types::StripeCustomer},
        subscriptions::subscriptions_errors::SubscriptionError,
        user::user_types::UserId,
    },
};

// Creates the Stripe customer of an organization and saves its id. Every organization has its own customer, also when
// one user owns many: that keeps their subscriptions and invoices apart.
// The customer gets the organization's name and the owner's email: Stripe sends the invoices there.
// Returns the customer's id. Does not check who is asking: the caller of this function does that.
pub async fn create_stripe_customer(
    db: &PgPool,
    stripe: &StripeClient,
    owner_id: &UserId,
    organization_id: Uuid,
) -> Result<String, SubscriptionError> {
    // Reads the organization's name and the owner's email. Changes nothing.
    // Returns Some({ name, email }), or None if either is gone by now. Err(sqlx::Error) if the database call fails.
    // `!` tells sqlx neither is NULL (it can't always prove that when reading from two tables).
    let owner = sqlx::query!(
        r#"
        SELECT "organization"."name" AS "organization_name!", "user"."email" AS "email!"
        FROM "organization", "user"
        WHERE "organization"."id" = $1 AND "user"."id" = $2
        "#,
        organization_id,
        owner_id.0
    )
    .fetch_optional(db)
    .await?;

    let Some(owner) = owner else {
        return Err(OrganizationError::NotFound.into());
    };

    // Creates the customer in Stripe. The metadata shows in Stripe's dashboard which organization it is.
    let organization_id_text = organization_id.to_string();
    let customer: StripeCustomer = stripe
        .post(
            "/v1/customers",
            &[
                ("name", owner.organization_name.as_str()),
                ("email", owner.email.as_str()),
                ("metadata[organizationId]", organization_id_text.as_str()),
            ],
        )
        .await?;

    // Saves the customer's id on the organization's row in "organizationSubscription", and creates the row if it has none.
    // COALESCE keeps an id that is already there: if two requests got here at the same moment, both use the first one's
    // customer. The other customer stays in Stripe unused, and costs nothing.
    // Returns the id that is saved now. Err(sqlx::Error) if the database call fails.
    // `!` tells sqlx it is never NULL.
    let customer_id = sqlx::query_scalar!(
        r#"
        INSERT INTO "organizationSubscription" ("organizationId", "stripeCustomerId", "createdAt", "updatedAt")
        VALUES ($1, $2, $3, $3)
        ON CONFLICT ("organizationId") DO UPDATE SET
            "stripeCustomerId" = COALESCE("organizationSubscription"."stripeCustomerId", EXCLUDED."stripeCustomerId"),
            "updatedAt" = EXCLUDED."updatedAt"
        RETURNING "stripeCustomerId" AS "stripe_customer_id!"
        "#,
        organization_id,
        customer.id,
        clock_now()
    )
    .fetch_one(db)
    .await?;

    Ok(customer_id)
}
