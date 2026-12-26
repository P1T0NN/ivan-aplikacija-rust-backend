-- A leaderboard no longer has its own lead: the team's lead ("team"."leadId") and the organization's owner run it.
-- This also drops the foreign key "leaderboardLeadUserIdFkey", which used the column.
ALTER TABLE "leaderboard" DROP COLUMN "leadUserId";

-- Every team has exactly one leaderboard, created together with the team. This stops a second one.
ALTER TABLE "leaderboard" ADD CONSTRAINT "leaderboardTeamIdKey" UNIQUE ("teamId");

-- No longer needed: the unique constraint has its own index on "teamId".
DROP INDEX "leaderboardTeamIdIdx";

-- Teams created before this get their leaderboard now: named after the team, with the prize going by money,
-- and its page showing both rankings (money and number of sales).
INSERT INTO "leaderboard" ("id", "organizationId", "teamId", "name", "metric", "showBoth")
SELECT gen_random_uuid(), "organizationId", "id", "name", 'money', TRUE
FROM "team"
WHERE NOT EXISTS (SELECT 1 FROM "leaderboard" WHERE "leaderboard"."teamId" = "team"."id");
