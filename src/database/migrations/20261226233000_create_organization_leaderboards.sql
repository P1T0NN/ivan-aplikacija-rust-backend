-- An organization now has a leaderboard of its own, which ranks its teams against each other.
-- It is a row of "leaderboard" without a team: "teamId" is NULL. A team's leaderboard still has its team, and deleting
-- the team still deletes it, so a team's leaderboard never turns into the organization's.
ALTER TABLE "leaderboard" ALTER COLUMN "teamId" DROP NOT NULL;

-- Every organization has exactly one, created together with the organization. This stops a second one.
CREATE UNIQUE INDEX "leaderboardOfOrganizationKey" ON "leaderboard" ("organizationId") WHERE "teamId" IS NULL;

-- Organizations created before this get theirs now: named after the organization, by money, without a prize.
-- A leaderboard's name has at most 50 characters and an organization's can be longer, so left() cuts it.
INSERT INTO "leaderboard" ("id", "organizationId", "name", "metric")
SELECT gen_random_uuid(), "id", rtrim(left("name", 50)), 'money'
FROM "organization";

-- The team that won, copied like the other names. "userId" and "userName" are its lead, who gets the prize.
-- NULL for a prize of a team's leaderboard: that one is won by a member, not by a team.
ALTER TABLE "leaderboardAward" ADD COLUMN "teamName" TEXT;

-- Same rule as before, now also for the organization's leaderboard: once its prize for a month was given out, the sales
-- of every team in that month are locked, because all of them counted for that ranking.
-- Still FALSE for a sale without a team: it counts for no leaderboard. Changes nothing.
CREATE OR REPLACE FUNCTION "saleMonthIsAwarded"("saleTeamId" UUID, "saleCreatedAt" TIMESTAMPTZ) RETURNS BOOLEAN AS $$
    SELECT EXISTS (
        SELECT 1
        FROM "team"
        JOIN "organization" ON "organization"."id" = "team"."organizationId"
        JOIN "leaderboard" ON "leaderboard"."organizationId" = "team"."organizationId"
            AND ("leaderboard"."teamId" = "team"."id" OR "leaderboard"."teamId" IS NULL)
        JOIN "leaderboardAward" ON "leaderboardAward"."leaderboardId" = "leaderboard"."id"
            AND "leaderboardAward"."month"
                = date_trunc('month', "saleCreatedAt" AT TIME ZONE "organization"."timeZone")::date
        WHERE "team"."id" = "saleTeamId"
    );
$$ LANGUAGE sql STABLE;
