-- What a leaderboard ranks by: money earned (the sum of the sales' amounts) or the number of sales.
CREATE TYPE "leaderboardMetric" AS ENUM ('money', 'sales');

-- Leaderboards: a monthly ranking of one team's members, by the sales recorded for that team.
-- Everyone in the team competes. That is read from "teamMember", never stored here.
-- IDs have no database default: the app generates a UUIDv7, like for "organization".
CREATE TABLE "leaderboard" (
    "id" UUID NOT NULL,
    "organizationId" UUID NOT NULL,
    -- Its team never changes. Deleting the team deletes the leaderboard; prizes already won stay ("leaderboardAward").
    "teamId" UUID NOT NULL,
    "name" TEXT NOT NULL,
    -- What it ranks by, and so who wins its prize.
    "metric" "leaderboardMetric" NOT NULL,
    -- TRUE: its page can also show the other ranking (a Money | Sales switch). The prize still goes by "metric".
    "showBoth" BOOLEAN NOT NULL DEFAULT FALSE,
    -- Its prizes, at most one per place: [{ "place": 1, "prize": "100 EUR bonus" }]. Empty when it offers none.
    "rewards" JSONB NOT NULL DEFAULT '[]',
    -- Who runs it: its creator, until it is handed to another member of the team.
    -- NULL once they are no longer in the team (left the team or the organization, or deleted their account).
    "leadUserId" TEXT,
    "createdAt" TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,

    CONSTRAINT "leaderboardPkey" PRIMARY KEY ("id"),
    CONSTRAINT "leaderboardOrganizationIdFkey"
        FOREIGN KEY ("organizationId") REFERENCES "organization" ("id") ON DELETE CASCADE,
    -- The team must be in the same organization as the leaderboard.
    CONSTRAINT "leaderboardTeamIdFkey"
        FOREIGN KEY ("teamId", "organizationId")
        REFERENCES "team" ("id", "organizationId") ON DELETE CASCADE,
    -- The lead must be a member of the leaderboard's team. Leaving the team only clears "leadUserId".
    CONSTRAINT "leaderboardLeadUserIdFkey"
        FOREIGN KEY ("teamId", "leadUserId")
        REFERENCES "teamMember" ("teamId", "userId") ON DELETE SET NULL ("leadUserId"),
    CONSTRAINT "leaderboardNameLength"
        CHECK (char_length("name") BETWEEN 1 AND 50),
    CONSTRAINT "leaderboardRewardsIsArray"
        CHECK (jsonb_typeof("rewards") = 'array')
);

-- Lists the leaderboards of an organization.
CREATE INDEX "leaderboardOrganizationIdIdx" ON "leaderboard" ("organizationId");

-- Lists a team's leaderboards, and finds the ones to change when a team is deleted or a member leaves it.
CREATE INDEX "leaderboardTeamIdIdx" ON "leaderboard" ("teamId");

-- The months that are over and whose prizes were already given out, one row per organization and month.
-- A month gets a row even if nobody won anything, so it is never checked again. The primary key makes sure
-- a month's prizes can't be given out twice.
CREATE TABLE "organizationMonthClose" (
    "organizationId" UUID NOT NULL,
    -- The first day of the month: 2026-12-01 means December 2026.
    "month" DATE NOT NULL,
    "closedAt" TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,

    CONSTRAINT "organizationMonthClosePkey" PRIMARY KEY ("organizationId", "month"),
    CONSTRAINT "organizationMonthCloseOrganizationIdFkey"
        FOREIGN KEY ("organizationId") REFERENCES "organization" ("id") ON DELETE CASCADE,
    CONSTRAINT "organizationMonthCloseMonthIsFirstDay"
        CHECK (EXTRACT(DAY FROM "month") = 1)
);

-- Who won what: one row per winner of a prize in a month that is over. Members tied for a place all win,
-- so one place can have several rows. The names, the prize and the score are copies, so renaming or deleting
-- the leaderboard, or deleting the winner's account, never changes what was won.
-- The ID has a database default: one INSERT ... SELECT adds all the winners at once, so the app can't generate them.
CREATE TABLE "leaderboardAward" (
    "id" UUID NOT NULL DEFAULT gen_random_uuid(),
    "organizationId" UUID NOT NULL,
    -- NULL once the leaderboard is deleted: a prize that was won still counts.
    "leaderboardId" UUID,
    "leaderboardName" TEXT NOT NULL,
    -- The first day of the month it was won in.
    "month" DATE NOT NULL,
    "place" INTEGER NOT NULL,
    "prize" TEXT NOT NULL,
    -- What the leaderboard ranked by, and the winning score: money in the smallest unit of the currency,
    -- or a number of sales.
    "metric" "leaderboardMetric" NOT NULL,
    "score" BIGINT NOT NULL,
    -- NULL once the winner's account is deleted; "userName" still says who won.
    "userId" TEXT,
    "userName" TEXT NOT NULL,
    -- When the winner saw the "you won" screen. NULL until then, so it is shown only once.
    "seenAt" TIMESTAMPTZ,
    "createdAt" TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,

    CONSTRAINT "leaderboardAwardPkey" PRIMARY KEY ("id"),
    CONSTRAINT "leaderboardAwardOrganizationIdFkey"
        FOREIGN KEY ("organizationId") REFERENCES "organization" ("id") ON DELETE CASCADE,
    CONSTRAINT "leaderboardAwardLeaderboardIdFkey"
        FOREIGN KEY ("leaderboardId") REFERENCES "leaderboard" ("id") ON DELETE SET NULL,
    CONSTRAINT "leaderboardAwardUserIdFkey"
        FOREIGN KEY ("userId") REFERENCES "user" ("id") ON DELETE SET NULL,
    CONSTRAINT "leaderboardAwardMonthIsFirstDay"
        CHECK (EXTRACT(DAY FROM "month") = 1),
    CONSTRAINT "leaderboardAwardPlacePositive"
        CHECK ("place" >= 1),
    -- Nobody wins a prize without a sale.
    CONSTRAINT "leaderboardAwardScorePositive"
        CHECK ("score" >= 1)
);

-- Finds the prizes a user won but has not seen yet. Holds only unseen rows, so it stays small.
CREATE INDEX "leaderboardAwardUserIdUnseenIdx" ON "leaderboardAward" ("userId") WHERE "seenAt" IS NULL;

-- Lists an organization's prizes by month.
CREATE INDEX "leaderboardAwardOrganizationIdMonthIdx" ON "leaderboardAward" ("organizationId", "month");

-- Lists one leaderboard's winners by month.
CREATE INDEX "leaderboardAwardLeaderboardIdMonthIdx" ON "leaderboardAward" ("leaderboardId", "month");
