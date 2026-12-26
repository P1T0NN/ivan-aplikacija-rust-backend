-- An optional text about what the team is for. NULL means the team has no description
-- (never an empty string: the length check refuses it, and the app saves a blank one as NULL).
ALTER TABLE "team"
    ADD COLUMN "description" TEXT,
    ADD CONSTRAINT "teamDescriptionLength"
        CHECK (char_length("description") BETWEEN 1 AND 500);
