-- Where the time in "trialEndsAt" comes from. After a transfer of ownership it can also be time from the previous owner's
-- subscription, and "trialUserId" alone can't tell that apart: the user who had the trial can become the owner again.
CREATE TYPE "trialEndsAtSource" AS ENUM (
    -- The free trial of "trialUserId".
    'trial',
    -- What was left of a previous owner's subscription: the month they paid for, or the extra days after a failed payment.
    'previous_subscription'
);

ALTER TABLE "organizationSubscription" ADD COLUMN "trialEndsAtSource" "trialEndsAtSource";

-- Fills it in for the rows that already have a "trialEndsAt". Until now every trial was 14 days (336 hours) from
-- "createdAt", so a later end was moved by a transfer. Changes nothing else.
UPDATE "organizationSubscription"
SET "trialEndsAtSource" = CASE
    WHEN "trialUserId" IS NOT NULL AND "trialEndsAt" <= "createdAt" + INTERVAL '336 hours'
        THEN 'trial'::"trialEndsAtSource"
    ELSE 'previous_subscription'::"trialEndsAtSource"
END
WHERE "trialEndsAt" IS NOT NULL;

-- Both or neither, so nothing can move "trialEndsAt" from NULL without saying where the time comes from.
ALTER TABLE "organizationSubscription"
    ADD CONSTRAINT "organizationSubscriptionTrialEndsAtHasSource"
    CHECK (("trialEndsAt" IS NULL) = ("trialEndsAtSource" IS NULL));
