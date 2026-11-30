CREATE TABLE "newsletterSubscriber" (
    "email" TEXT NOT NULL,
    "subscribedAt" TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    "unsubscribedAt" TIMESTAMPTZ,

    CONSTRAINT "newsletterSubscriberPkey" PRIMARY KEY ("email"),
    CONSTRAINT "newsletterSubscriberEmailNormalized"
        CHECK ("email" <> '' AND "email" = lower(btrim("email")))
);
