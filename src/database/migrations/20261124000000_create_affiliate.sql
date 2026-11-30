-- Apply the Better Auth schema first so each enrollment can reference an existing user.
CREATE TABLE "affiliate" (
    "userId" TEXT NOT NULL,
    "affiliateCode" TEXT NOT NULL,
    "isActive" BOOLEAN NOT NULL DEFAULT TRUE,
    "createdAt" TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,

    CONSTRAINT "affiliatePkey" PRIMARY KEY ("userId"),
    CONSTRAINT "affiliateUserIdFkey"
        FOREIGN KEY ("userId") REFERENCES "user" ("id") ON DELETE CASCADE,
    CONSTRAINT "affiliateCodeKey" UNIQUE ("affiliateCode"),
    CONSTRAINT "affiliateCodeFormat"
        CHECK ("affiliateCode" ~ '^[a-z0-9_-]{1,64}$')
);
