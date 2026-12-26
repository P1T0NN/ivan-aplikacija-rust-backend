-- Lists one team's sales by when they were recorded, so a period (like the last 30 days) doesn't read all of its sales.
CREATE INDEX "saleTeamIdCreatedAtIdx" ON "sale" ("teamId", "createdAt");

-- No longer needed: the new index starts with "teamId" too, so it also finds a team's sales when the team is deleted.
DROP INDEX "saleTeamIdIdx";
