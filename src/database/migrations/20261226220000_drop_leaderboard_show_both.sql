-- A leaderboard has only one ranking now, by its own "metric", so it no longer needs to say if it shows both.
ALTER TABLE "leaderboard" DROP COLUMN "showBoth";
