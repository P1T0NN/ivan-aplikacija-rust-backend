-- A team's description can be at most 100 characters (was 500).
-- Fails without changing anything if a team already has a longer description.
ALTER TABLE "team"
    DROP CONSTRAINT "teamDescriptionLength",
    ADD CONSTRAINT "teamDescriptionLength"
        CHECK (char_length("description") BETWEEN 1 AND 100);
