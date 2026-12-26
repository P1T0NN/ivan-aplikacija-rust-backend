-- Every team always has a lead: "leadId" can no longer be NULL.
-- Before, "leadId" became NULL when the lead stopped being a member of the team. Now the database refuses that:
-- the team needs a new lead first. ("creatorId" is unchanged: it still becomes NULL if the creator's account is deleted.)
ALTER TABLE "team" DROP CONSTRAINT "teamLeadIdFkey";

-- Teams that have no lead right now get their organization's owner as the lead.
-- The lead must be a member of the team, so first adds the owner to those teams (skipped if already in it).
INSERT INTO "teamMember" ("teamId", "organizationId", "userId")
SELECT "team"."id", "team"."organizationId", "organizationMember"."userId"
FROM "team"
JOIN "organizationRole"
    ON "organizationRole"."organizationId" = "team"."organizationId" AND "organizationRole"."isOwner"
JOIN "organizationMember" ON "organizationMember"."roleId" = "organizationRole"."id"
WHERE "team"."leadId" IS NULL
ON CONFLICT ("teamId", "userId") DO NOTHING;

-- Then makes the owner the lead of those teams.
UPDATE "team"
SET "leadId" = "organizationMember"."userId"
FROM "organizationRole"
JOIN "organizationMember" ON "organizationMember"."roleId" = "organizationRole"."id"
WHERE "organizationRole"."organizationId" = "team"."organizationId"
    AND "organizationRole"."isOwner"
    AND "team"."leadId" IS NULL;

ALTER TABLE "team"
    ALTER COLUMN "leadId" SET NOT NULL,
    -- The lead must be a member of this same team.
    -- No ON DELETE: removing the lead's "teamMember" row fails while they are still the lead.
    -- Checked at commit (DEFERRED), because a new team needs its lead's "teamMember" row and that row needs the team.
    -- Deleting a whole team or organization still works: the team and its members are both gone at commit.
    ADD CONSTRAINT "teamLeadIdFkey"
        FOREIGN KEY ("id", "leadId") REFERENCES "teamMember" ("teamId", "userId")
        DEFERRABLE INITIALLY DEFERRED;
