-- Answers if a sale counted for a month whose leaderboard prize was already given out. Such a sale can't be deleted:
-- it would change the ranking of a month that already has its winners.
-- TRUE if the leaderboard of the sale's team has a prize in "leaderboardAward" for the month the sale was recorded in,
-- in the organization's time zone. FALSE otherwise, also for a sale without a team. Changes nothing.
-- One function, so deleting a sale and the "can_delete" of the sales lists always follow the same rule.
CREATE FUNCTION "saleMonthIsAwarded"("saleTeamId" UUID, "saleCreatedAt" TIMESTAMPTZ) RETURNS BOOLEAN AS $$
    SELECT EXISTS (
        SELECT 1
        FROM "leaderboard"
        JOIN "organization" ON "organization"."id" = "leaderboard"."organizationId"
        JOIN "leaderboardAward" ON "leaderboardAward"."leaderboardId" = "leaderboard"."id"
            AND "leaderboardAward"."month"
                = date_trunc('month', "saleCreatedAt" AT TIME ZONE "organization"."timeZone")::date
        WHERE "leaderboard"."teamId" = "saleTeamId"
    );
$$ LANGUAGE sql STABLE;
