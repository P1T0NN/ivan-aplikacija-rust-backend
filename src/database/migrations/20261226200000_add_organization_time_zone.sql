-- The time zone an organization's months follow, the same for all its members: a leaderboard's month starts and ends
-- at midnight there. A name like 'Europe/Belgrade', never an offset like '+01:00', which is wrong half of the year
-- in countries that change the clock.
-- Rust checks the name: only the ones in src/utils/time_zones/time_zones_config.rs can be picked.
-- Every existing organization gets Europe/Belgrade, and so does a new one that doesn't pick a time zone
-- (the same default as DEFAULT_TIME_ZONE in that file).
ALTER TABLE "organization" ADD COLUMN "timeZone" TEXT NOT NULL DEFAULT 'Europe/Belgrade';
