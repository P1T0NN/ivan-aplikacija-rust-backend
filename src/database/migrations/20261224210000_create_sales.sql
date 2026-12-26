-- What a custom field on "Record a Sale" accepts: only digits, no digits, or anything.
CREATE TYPE "saleFieldType" AS ENUM ('number', 'text', 'any');

-- The custom fields an organization adds to its "Record a Sale" page (for example "Customer" or "Invoice number"),
-- shown in "position" order. Every sale has an amount, so that is never a custom field.
-- IDs have no database default: the app generates a UUIDv7, like for "organization".
CREATE TABLE "saleField" (
    "id" UUID NOT NULL,
    "organizationId" UUID NOT NULL,
    "name" TEXT NOT NULL,
    "type" "saleFieldType" NOT NULL,
    -- FALSE: a sale can't be saved while this field is blank.
    "isOptional" BOOLEAN NOT NULL DEFAULT TRUE,
    "position" INTEGER NOT NULL,
    "createdAt" TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,

    CONSTRAINT "saleFieldPkey" PRIMARY KEY ("id"),
    CONSTRAINT "saleFieldOrganizationIdFkey"
        FOREIGN KEY ("organizationId") REFERENCES "organization" ("id") ON DELETE CASCADE,
    CONSTRAINT "saleFieldNameLength"
        CHECK (char_length("name") BETWEEN 1 AND 40)
);

-- Lists one organization's custom fields in the order they are shown.
CREATE INDEX "saleFieldOrganizationIdPositionIdx" ON "saleField" ("organizationId", "position");

-- Sales: each row is one sale a member recorded for themselves in an organization.
CREATE TABLE "sale" (
    "id" UUID NOT NULL,
    "organizationId" UUID NOT NULL,
    -- Who recorded it. Leaving the organization does not change it. NULL once that user's account is deleted:
    -- the organization keeps the sale, and "userName" still says whose it was.
    "userId" TEXT,
    -- A copy of the seller's name from when the sale was recorded.
    "userName" TEXT NOT NULL,
    -- The team the sale was recorded for. It never moves to another team, even if the seller leaves the team.
    -- NULL if the seller was in no team, or if the team was deleted later.
    "teamId" UUID,
    -- In the smallest unit of the currency (12.50 is saved as 1250), so adding sales up is always exact.
    "amount" BIGINT NOT NULL,
    -- The custom fields as they were filled in, in the order they were shown, blank ones left out:
    -- [{ "name": "Customer", "value": "Ana" }]. A copy, so changing or deleting a "saleField" never changes old sales.
    "fields" JSONB NOT NULL DEFAULT '[]',
    "createdAt" TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,

    CONSTRAINT "salePkey" PRIMARY KEY ("id"),
    CONSTRAINT "saleOrganizationIdFkey"
        FOREIGN KEY ("organizationId") REFERENCES "organization" ("id") ON DELETE CASCADE,
    CONSTRAINT "saleUserIdFkey"
        FOREIGN KEY ("userId") REFERENCES "user" ("id") ON DELETE SET NULL,
    -- The team must be in the same organization as the sale. Deleting the team only clears "teamId".
    CONSTRAINT "saleTeamIdFkey"
        FOREIGN KEY ("teamId", "organizationId")
        REFERENCES "team" ("id", "organizationId") ON DELETE SET NULL ("teamId"),
    -- More than 0 and at most 100,000,000.00: far above any real sale, low enough to catch typos.
    CONSTRAINT "saleAmountRange"
        CHECK ("amount" BETWEEN 1 AND 10000000000),
    CONSTRAINT "saleFieldsIsArray"
        CHECK (jsonb_typeof("fields") = 'array')
);

-- Lists every sale of one organization by when it was recorded.
CREATE INDEX "saleOrganizationIdCreatedAtIdIdx" ON "sale" ("organizationId", "createdAt", "id");

-- Lists one member's sales in one organization by when they were recorded.
CREATE INDEX "saleOrganizationIdUserIdCreatedAtIdx" ON "sale" ("organizationId", "userId", "createdAt");

-- Finds a user's sales, to clear "userId" when their account is deleted.
CREATE INDEX "saleUserIdIdx" ON "sale" ("userId");

-- Finds a team's sales, to clear "teamId" when the team is deleted.
CREATE INDEX "saleTeamIdIdx" ON "sale" ("teamId");
