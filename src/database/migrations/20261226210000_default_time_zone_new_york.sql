-- A new organization that doesn't pick a time zone now gets America/New_York instead of Europe/Belgrade
-- (the same default as DEFAULT_TIME_ZONE in src/utils/time_zones/time_zones_config.rs).
-- Existing organizations keep the time zone they have.
ALTER TABLE "organization" ALTER COLUMN "timeZone" SET DEFAULT 'America/New_York';
