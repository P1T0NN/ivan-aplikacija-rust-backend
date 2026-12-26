-- Deleting an account is confirmed with a 6-digit code sent by email (POST /me/account-deletion/code),
-- which the user then sends back with DELETE /me.
-- One row per user: asking for a new code replaces the old one (and resets the attempts).
-- Only the code's SHA-256 hash is stored, never the code itself.
-- "attempts" counts wrong codes sent; after ACCOUNT_DELETION_CODE_MAX_ATTEMPTS the code stops working
-- and the user must ask for a new one, so the 1,000,000 possible codes can't be tried one by one.
-- Deleting the user deletes their row too (ON DELETE CASCADE).
CREATE TABLE "accountDeletionCode" (
    "userId" TEXT NOT NULL,
    "codeHash" TEXT NOT NULL,
    "attempts" INTEGER NOT NULL DEFAULT 0,
    "expiresAt" TIMESTAMPTZ NOT NULL,
    "createdAt" TIMESTAMPTZ NOT NULL,
    CONSTRAINT "accountDeletionCodePkey" PRIMARY KEY ("userId"),
    CONSTRAINT "accountDeletionCodeUserIdFkey"
        FOREIGN KEY ("userId") REFERENCES "user" ("id") ON DELETE CASCADE,
    CONSTRAINT "accountDeletionCodeAttemptsNonNegative" CHECK ("attempts" >= 0)
);

-- Refuses to delete the owner's membership while the organization still exists, under the name
-- "organizationMemberOwnerRequired". Without this, deleting a user (DELETE /me, or anything else that deletes
-- a "user" row) would cascade to their memberships and leave the organizations they own without an owner.
-- The whole statement fails, so the user is not deleted either.
-- Leaving and removing a member already refuse the owner in Rust; this is the safety net under all of them.
-- Ownership changes with UPDATE (transfer ownership), never DELETE, so it is not affected.
-- Skipped when the whole organization is being deleted (the daily cron for archived organizations):
-- its members and roles go away together then, like "organizationRoleBlockDeleteInUse".
CREATE FUNCTION "organizationMemberBlockDeleteOwner"() RETURNS TRIGGER AS $$
BEGIN
    IF EXISTS (SELECT 1 FROM "organization" WHERE "id" = OLD."organizationId")
        AND EXISTS (SELECT 1 FROM "organizationRole" WHERE "id" = OLD."roleId" AND "isOwner") THEN
        RAISE EXCEPTION 'user % owns organization %', OLD."userId", OLD."organizationId"
            USING ERRCODE = 'restrict_violation',
                  CONSTRAINT = 'organizationMemberOwnerRequired',
                  TABLE = 'organizationMember';
    END IF;
    RETURN OLD;
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER "organizationMemberBlockDeleteOwner"
    BEFORE DELETE ON "organizationMember"
    FOR EACH ROW EXECUTE FUNCTION "organizationMemberBlockDeleteOwner"();
