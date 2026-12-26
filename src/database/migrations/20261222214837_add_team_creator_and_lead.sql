-- Who created a team, and who leads it. Both are the same user when the team is created;
-- the lead can later hand the team over to another member of it ("leadId" changes, "creatorId" never does).
-- Rust always sets both when it creates a team. They are nullable only for what happens later:
--   "creatorId" becomes NULL if that user's account is deleted;
--   "leadId" becomes NULL if the lead stops being a member of the team (leaves the team or the organization,
--   is removed, or deletes their account). The team and its other members stay, without a lead.
ALTER TABLE "team"
    ADD COLUMN "creatorId" TEXT,
    ADD COLUMN "leadId" TEXT,
    ADD CONSTRAINT "teamCreatorIdFkey"
        FOREIGN KEY ("creatorId") REFERENCES "user" ("id") ON DELETE SET NULL,
    -- The lead must be a member of this same team.
    -- Checked at commit (DEFERRED), because a new team needs its lead's "teamMember" row and that row needs the team:
    -- inside one transaction, insert the team first, then the member.
    ADD CONSTRAINT "teamLeadIdFkey"
        FOREIGN KEY ("id", "leadId") REFERENCES "teamMember" ("teamId", "userId")
        ON DELETE SET NULL ("leadId")
        DEFERRABLE INITIALLY DEFERRED;

-- Finds the teams a user created, to clear "creatorId" when that user is deleted.
CREATE INDEX "teamCreatorIdIdx" ON "team" ("creatorId");
