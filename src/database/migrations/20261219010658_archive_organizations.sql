-- Deleting an organization archives it first: the owner can restore it for 30 days
-- (ORGANIZATION_RESTORE_WINDOW_IN_DAYS in organizations_config.rs). A daily cron then deletes it for good,
-- and ON DELETE CASCADE removes its roles, members, invitations and join requests with it.
-- NULL: the organization is active. A time: when the owner archived it.
-- While archived, nobody can read or change anything in it: the membership check treats it as missing.
ALTER TABLE "organization" ADD COLUMN "archivedAt" TIMESTAMPTZ;

-- Lets the daily cron find the archived organizations whose restore period has ended without reading every organization.
CREATE INDEX "organizationArchivedAtIdx" ON "organization" ("archivedAt") WHERE "archivedAt" IS NOT NULL;
