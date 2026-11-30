-- One row per bucket key. Capacity, refill rate and cost live in Rust (policy map), not here.
-- camelCase names must be double-quoted in every query, or Postgres folds them to lowercase.

CREATE TYPE "ratelimitScope" AS ENUM ('global', 'target', 'user');

CREATE TABLE "ratelimitBucket" (
    "bucketKey"   TEXT PRIMARY KEY,
    "scope"       "ratelimitScope" NOT NULL,
    -- shortcut: no foreign key yet, add REFERENCES "user"("id") ON DELETE CASCADE once a user table exists.
    "userId"      UUID,
    "tokens"      DOUBLE PRECISION NOT NULL,
    "refilledAt"  TIMESTAMPTZ NOT NULL,
    -- Only global keys use it: the 60 s lockout.
    "lockedUntil" TIMESTAMPTZ,
    -- refilledAt + time to refill to full. Past it, the row means the same as a missing row.
    "expiresAt"   TIMESTAMPTZ NOT NULL,

    CONSTRAINT "ratelimitBucketUserIdMatchesScope"
        CHECK (("scope" = 'user') = ("userId" IS NOT NULL))
);

CREATE INDEX "ratelimitBucketExpiresAtIdx" ON "ratelimitBucket" ("expiresAt");
