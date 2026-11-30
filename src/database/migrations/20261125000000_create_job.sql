CREATE TYPE "jobStatus" AS ENUM ('pending', 'running', 'success', 'failed');

CREATE TABLE "job" (
    "id" UUID NOT NULL DEFAULT gen_random_uuid(),
    "jobType" TEXT NOT NULL,
    "payload" JSONB NOT NULL,
    "status" "jobStatus" NOT NULL DEFAULT 'pending',
    "attemptCount" SMALLINT NOT NULL DEFAULT 0,
    "runAt" TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    "claimExpiresAt" TIMESTAMPTZ,
    "lastError" TEXT,
    "createdAt" TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    "finishedAt" TIMESTAMPTZ,

    CONSTRAINT "jobPkey" PRIMARY KEY ("id"),
    CONSTRAINT "jobAttemptCountMatchesStatus" CHECK (
        ("status" = 'pending' AND "attemptCount" BETWEEN 0 AND 5)
        OR ("status" IN ('running', 'success') AND "attemptCount" BETWEEN 1 AND 6)
        OR ("status" = 'failed' AND "attemptCount" = 6)
    ),
    CONSTRAINT "jobClaimMatchesStatus"
        CHECK (("status" = 'running') = ("claimExpiresAt" IS NOT NULL)),
    CONSTRAINT "jobFinishedAtMatchesStatus"
        CHECK (("status" IN ('success', 'failed')) = ("finishedAt" IS NOT NULL)),
    CONSTRAINT "jobFailedHasError"
        CHECK ("status" <> 'failed' OR "lastError" IS NOT NULL)
);

CREATE INDEX "jobPendingRunAtIdx" ON "job" ("runAt", "id") WHERE "status" = 'pending';
CREATE INDEX "jobRunningClaimExpiryIdx" ON "job" ("claimExpiresAt") WHERE "status" = 'running';
