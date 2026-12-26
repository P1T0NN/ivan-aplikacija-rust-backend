-- Join codes and join requests: a platform user who knows an organization's join code asks to join,
-- and a member with 'manage_join_requests' accepts (the user gets the default role) or declines.

-- Makes a random 8-character join code like 'K7QM4XPA': uppercase letters and digits without the look-alikes
-- 0/O and 1/I, so 32 possible characters. The randomness comes from gen_random_uuid() (a strong random source):
-- each of 8 random bytes picks one character (256 is a multiple of 32, so every character is equally likely).
-- Bytes 6 and 8 of a UUID hold fixed version bits, so bytes 0-5 and 10-11 are used.
-- Used as the column default below, for existing organizations, and to regenerate a code ("joinCode" = DEFAULT).
CREATE FUNCTION "organizationGenerateJoinCode"() RETURNS TEXT AS $$
DECLARE
    alphabet CONSTANT TEXT := 'ABCDEFGHJKLMNPQRSTUVWXYZ23456789';
    random_bytes BYTEA := uuid_send(gen_random_uuid());
    byte_positions CONSTANT INT[] := ARRAY[0, 1, 2, 3, 4, 5, 10, 11];
    code TEXT := '';
    position INT;
BEGIN
    FOREACH position IN ARRAY byte_positions LOOP
        code := code || substr(alphabet, get_byte(random_bytes, position) % 32 + 1, 1);
    END LOOP;
    RETURN code;
END;
$$ LANGUAGE plpgsql VOLATILE;

-- Every organization gets a join code. Adding the column with a volatile default gives every existing
-- organization its own code, and new organizations get one without create_organization setting it.
-- 32^8 (about a trillion) possible codes, so two organizations getting the same one is practically impossible;
-- the unique constraint still refuses it if it ever happens.
ALTER TABLE "organization"
    ADD COLUMN "joinCode" TEXT NOT NULL DEFAULT "organizationGenerateJoinCode"(),
    ADD CONSTRAINT "organizationJoinCodeKey" UNIQUE ("joinCode"),
    ADD CONSTRAINT "organizationJoinCodeFormat"
        CHECK ("joinCode" ~ '^[ABCDEFGHJKLMNPQRSTUVWXYZ23456789]{8}$');

-- Who may accept and decline join requests. The owner role has it automatically ("isOwner" means every permission).
ALTER TYPE "organizationPermission" ADD VALUE 'manage_join_requests';

-- Where a join request stands. A request starts 'pending' and is then accepted or declined, never changed again.
CREATE TYPE "organizationJoinRequestStatus" AS ENUM (
    'pending',
    'accepted',
    'declined'
);

-- One user asking to join one organization with its join code.
-- Requests are kept after they are decided (accepted or declined), so there is a history of who decided what.
CREATE TABLE "organizationJoinRequest" (
    "id" UUID NOT NULL,
    "organizationId" UUID NOT NULL,
    "userId" TEXT NOT NULL,
    "status" "organizationJoinRequestStatus" NOT NULL DEFAULT 'pending',
    -- Who accepted or declined it, and when. Both NULL while pending.
    -- "decidedBy" becomes NULL if that user is deleted later; "decidedAt" stays.
    "decidedBy" TEXT,
    "decidedAt" TIMESTAMPTZ,
    "createdAt" TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,

    CONSTRAINT "organizationJoinRequestPkey" PRIMARY KEY ("id"),
    CONSTRAINT "organizationJoinRequestOrganizationIdFkey"
        FOREIGN KEY ("organizationId") REFERENCES "organization" ("id") ON DELETE CASCADE,
    CONSTRAINT "organizationJoinRequestUserIdFkey"
        FOREIGN KEY ("userId") REFERENCES "user" ("id") ON DELETE CASCADE,
    CONSTRAINT "organizationJoinRequestDecidedByFkey"
        FOREIGN KEY ("decidedBy") REFERENCES "user" ("id") ON DELETE SET NULL,
    -- A pending request has no decision time; an accepted or declined one has one.
    CONSTRAINT "organizationJoinRequestDecidedAtMatchesStatus"
        CHECK (("status" = 'pending') = ("decidedAt" IS NULL))
);

-- At most one pending request per user per organization. After a decline the user may ask again.
-- Also serves "list the pending requests of an organization".
CREATE UNIQUE INDEX "organizationJoinRequestPendingKey"
    ON "organizationJoinRequest" ("organizationId", "userId")
    WHERE "status" = 'pending';

-- Finds one user's requests (and their rows when the user is deleted).
CREATE INDEX "organizationJoinRequestUserIdIdx" ON "organizationJoinRequest" ("userId");
