-- Organizations (tenants). Users join them through "organizationMember".
-- IDs have no database default: the app generates a UUIDv7 (time-ordered, keeps the index compact).
CREATE TABLE "organization" (
    "id" UUID NOT NULL,
    "name" TEXT NOT NULL,
    "slug" TEXT NOT NULL,
    "createdAt" TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,

    CONSTRAINT "organizationPkey" PRIMARY KEY ("id"),
    CONSTRAINT "organizationSlugKey" UNIQUE ("slug"),
    CONSTRAINT "organizationSlugFormat"
        CHECK ("slug" ~ '^[a-z0-9-]{1,64}$'),
    CONSTRAINT "organizationNameLength"
        CHECK (char_length("name") BETWEEN 1 AND 100)
);

-- The fixed list of things a role can allow. Code checks these by name, so new ones are added here
-- in a migration, never by users. Roles themselves are data (rows in "organizationRole").
CREATE TYPE "organizationPermission" AS ENUM (
    'view_members',
    'invite_members',
    'remove_members',
    'change_member_roles',
    'manage_roles',
    'edit_organization'
);

-- Roles inside one organization. Separate from the platform-wide "user"."role".
-- Every organization gets two roles when it is created:
--   the owner role ("isOwner"): given to the creator, has every permission, can't be edited or deleted;
--   the default role ("isDefault", named 'Member'): given to everyone who joins later.
-- Owners can add more roles of their own.
CREATE TABLE "organizationRole" (
    "id" UUID NOT NULL,
    "organizationId" UUID NOT NULL,
    "name" TEXT NOT NULL,
    "isOwner" BOOLEAN NOT NULL DEFAULT FALSE,
    "isDefault" BOOLEAN NOT NULL DEFAULT FALSE,
    "createdAt" TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,

    CONSTRAINT "organizationRolePkey" PRIMARY KEY ("id"),
    -- Target for the composite foreign keys below: "this role, in this organization".
    CONSTRAINT "organizationRoleIdOrganizationIdKey" UNIQUE ("id", "organizationId"),
    CONSTRAINT "organizationRoleOrganizationIdFkey"
        FOREIGN KEY ("organizationId") REFERENCES "organization" ("id") ON DELETE CASCADE,
    CONSTRAINT "organizationRoleNameLength"
        CHECK (char_length("name") BETWEEN 1 AND 50),
    -- The owner role is never the role new members get.
    CONSTRAINT "organizationRoleOwnerNotDefault"
        CHECK (NOT ("isOwner" AND "isDefault"))
);

-- Role names are unique inside one organization, ignoring case ("Admin" and "admin" clash).
-- Also serves "list the roles of an organization".
CREATE UNIQUE INDEX "organizationRoleNameKey"
    ON "organizationRole" ("organizationId", lower("name"));

-- At most one owner role per organization.
CREATE UNIQUE INDEX "organizationRoleOneOwnerKey"
    ON "organizationRole" ("organizationId") WHERE "isOwner";

-- At most one default (new member) role per organization.
CREATE UNIQUE INDEX "organizationRoleOneDefaultKey"
    ON "organizationRole" ("organizationId") WHERE "isDefault";

-- Which permissions each role has: one row per (role, permission) pair.
-- The owner role has no rows here: "isOwner" means every permission, including ones added later.
CREATE TABLE "organizationRolePermission" (
    "roleId" UUID NOT NULL,
    "permission" "organizationPermission" NOT NULL,

    CONSTRAINT "organizationRolePermissionPkey" PRIMARY KEY ("roleId", "permission"),
    CONSTRAINT "organizationRolePermissionRoleIdFkey"
        FOREIGN KEY ("roleId") REFERENCES "organizationRole" ("id") ON DELETE CASCADE
);

-- Which users belong to which organization, and with what role.
-- The primary key (organizationId, userId) makes the per-request access check a single index lookup.
CREATE TABLE "organizationMember" (
    "organizationId" UUID NOT NULL,
    "userId" TEXT NOT NULL,
    "roleId" UUID NOT NULL,
    "createdAt" TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,

    CONSTRAINT "organizationMemberPkey" PRIMARY KEY ("organizationId", "userId"),
    CONSTRAINT "organizationMemberOrganizationIdFkey"
        FOREIGN KEY ("organizationId") REFERENCES "organization" ("id") ON DELETE CASCADE,
    CONSTRAINT "organizationMemberUserIdFkey"
        FOREIGN KEY ("userId") REFERENCES "user" ("id") ON DELETE CASCADE,
    -- The role must belong to the same organization as the member.
    -- No ON DELETE: deleting a role that members still have fails. The trigger
    -- "organizationRoleBlockDeleteInUse" below catches that first and reports it as "organizationRoleInUse".
    -- This is NO ACTION, checked at the end of the statement, so deleting a whole organization
    -- still works: the cascade removes its members and its roles in the same statement.
    CONSTRAINT "organizationMemberRoleIdFkey"
        FOREIGN KEY ("roleId", "organizationId")
        REFERENCES "organizationRole" ("id", "organizationId")
);

-- Refuses to delete a role that members still have, under its own name "organizationRoleInUse".
-- Without this, the foreign key above would refuse it too, but under the name "organizationMemberRoleIdFkey",
-- the same name it uses when a member is given a role that does not exist, so Rust could not tell the two apart.
-- Skipped when the whole organization is being deleted: its members and roles go away together then.
CREATE FUNCTION "organizationRoleBlockDeleteInUse"() RETURNS TRIGGER AS $$
BEGIN
    IF EXISTS (SELECT 1 FROM "organization" WHERE "id" = OLD."organizationId")
        AND EXISTS (SELECT 1 FROM "organizationMember" WHERE "roleId" = OLD."id") THEN
        RAISE EXCEPTION 'role % is still assigned to members', OLD."id"
            USING ERRCODE = 'foreign_key_violation',
                  CONSTRAINT = 'organizationRoleInUse',
                  TABLE = 'organizationRole';
    END IF;
    RETURN OLD;
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER "organizationRoleBlockDeleteInUse"
    BEFORE DELETE ON "organizationRole"
    FOR EACH ROW EXECUTE FUNCTION "organizationRoleBlockDeleteInUse"();

-- Lists every organization one user belongs to ("my organizations").
CREATE INDEX "organizationMemberUserIdIdx" ON "organizationMember" ("userId");

-- Finds the members that have one role: counting owners (LastOwner) and the
-- "is this role still in use" check when a role is deleted.
CREATE INDEX "organizationMemberRoleIdIdx" ON "organizationMember" ("roleId");

-- Pending and accepted invitations to join an organization.
-- No role here: whoever accepts gets the organization's default role ('Member').
-- Only a hash of the invite token is stored, so a database leak does not expose usable links.
CREATE TABLE "organizationInvitation" (
    "id" UUID NOT NULL,
    "organizationId" UUID NOT NULL,
    "email" TEXT NOT NULL,
    "invitedBy" TEXT NOT NULL,
    "tokenHash" TEXT NOT NULL,
    "expiresAt" TIMESTAMPTZ NOT NULL,
    "acceptedAt" TIMESTAMPTZ,
    "createdAt" TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,

    CONSTRAINT "organizationInvitationPkey" PRIMARY KEY ("id"),
    CONSTRAINT "organizationInvitationTokenHashKey" UNIQUE ("tokenHash"),
    CONSTRAINT "organizationInvitationOrganizationIdFkey"
        FOREIGN KEY ("organizationId") REFERENCES "organization" ("id") ON DELETE CASCADE,
    CONSTRAINT "organizationInvitationInvitedByFkey"
        FOREIGN KEY ("invitedBy") REFERENCES "user" ("id") ON DELETE CASCADE
);

-- At most one open (not yet accepted) invitation per email per organization, case-insensitive.
-- Also serves "list open invitations for an organization".
CREATE UNIQUE INDEX "organizationInvitationOpenEmailKey"
    ON "organizationInvitation" ("organizationId", lower("email"))
    WHERE "acceptedAt" IS NULL;

-- Lists invitations sent to one email address ("invitations for me").
CREATE INDEX "organizationInvitationEmailIdx"
    ON "organizationInvitation" (lower("email"));
