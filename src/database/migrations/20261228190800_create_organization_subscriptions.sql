-- What each organization pays for using the platform. Every organization is paid for separately, with one monthly price,
-- on the website. Only used while SUBSCRIPTION_PAYMENTS_ENABLED (organizations_config.rs) is true.

-- TRUE: the organization never has to pay. Only a platform admin changes it, never the owner and never Stripe.
-- The default is TRUE, so every organization that already exists, and every one created while payments are off, is free
-- and stays free when payments are turned on. While they are on, create_organization saves FALSE.
ALTER TABLE "organization" ADD COLUMN "isFree" BOOLEAN NOT NULL DEFAULT TRUE;

-- The state of a Stripe subscription. The values are Stripe's own, so they are saved exactly as Stripe sends them.
CREATE TYPE "subscriptionStatus" AS ENUM (
    'incomplete',
    'incomplete_expired',
    'trialing',
    'active',
    'past_due',
    'canceled',
    'unpaid',
    'paused'
);

-- At most one row per organization, deleted together with it. Its free trial and its Stripe subscription are separate:
-- a trial never touches Stripe, so an organization can have a trial, a subscription, both or neither.
-- No row: it has neither, like the free organizations ("organization"."isFree").
CREATE TABLE "organizationSubscription" (
    "organizationId" UUID NOT NULL,
    -- The user whose free trial this organization used. NULL: it has no trial, or that user deleted their account.
    "trialUserId" TEXT,
    -- When the trial ends. NULL: the organization never had one. Stays filled in after the trial is over.
    "trialEndsAt" TIMESTAMPTZ,
    -- NULL until the owner first opens Stripe's payment page.
    "stripeCustomerId" TEXT,
    -- These two are NULL until the owner first pays.
    "stripeSubscriptionId" TEXT,
    "status" "subscriptionStatus",
    -- When the current month of the subscription ends. Paid for if "status" is 'active'. If a renewal fails, Stripe still
    -- moves this to the end of the new, unpaid month.
    "currentPeriodEnd" TIMESTAMPTZ,
    -- When the payment failed. The organization still works for a few days after this
    -- (ORGANIZATION_PAYMENT_GRACE_IN_DAYS in organizations_config.rs). NULL unless "status" is 'past_due'.
    "pastDueSince" TIMESTAMPTZ,
    -- TRUE: cancelled, but it keeps working until "currentPeriodEnd".
    "cancelAtPeriodEnd" BOOLEAN NOT NULL DEFAULT FALSE,
    "createdAt" TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    "updatedAt" TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,

    CONSTRAINT "organizationSubscriptionPkey" PRIMARY KEY ("organizationId"),
    CONSTRAINT "organizationSubscriptionOrganizationIdFkey"
        FOREIGN KEY ("organizationId") REFERENCES "organization" ("id") ON DELETE CASCADE,
    -- SET NULL, not CASCADE: the organization can have a new owner by then, who keeps the trial and the subscription.
    CONSTRAINT "organizationSubscriptionTrialUserIdFkey"
        FOREIGN KEY ("trialUserId") REFERENCES "user" ("id") ON DELETE SET NULL,
    -- One trial per user, however many organizations they create. NULLs don't count as equal, so organizations
    -- without a trial never clash.
    CONSTRAINT "organizationSubscriptionTrialUserIdKey" UNIQUE ("trialUserId"),
    -- Two organizations can never share a Stripe customer or subscription. Also finds the organization for a Stripe event.
    CONSTRAINT "organizationSubscriptionStripeCustomerIdKey" UNIQUE ("stripeCustomerId"),
    CONSTRAINT "organizationSubscriptionStripeSubscriptionIdKey" UNIQUE ("stripeSubscriptionId"),
    CONSTRAINT "organizationSubscriptionTrialHasEnd"
        CHECK ("trialUserId" IS NULL OR "trialEndsAt" IS NOT NULL),
    -- A subscription always has a customer and a status. A customer can exist without a subscription: Stripe's payment
    -- page was opened, but nobody has paid yet.
    CONSTRAINT "organizationSubscriptionStripeComplete"
        CHECK (
            ("stripeSubscriptionId" IS NULL) = ("status" IS NULL)
            AND ("stripeSubscriptionId" IS NULL OR "stripeCustomerId" IS NOT NULL)
        ),
    -- IS NOT DISTINCT FROM is "=" that also works when "status" is NULL.
    CONSTRAINT "organizationSubscriptionPastDueSinceMatchesStatus"
        CHECK (("status" IS NOT DISTINCT FROM 'past_due') = ("pastDueSince" IS NOT NULL))
);
