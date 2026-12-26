-- Teams: smaller groups of people inside one organization. Users join them through "teamMember".
-- Being in the organization does not put anyone in a team; each team has its own list of members.
-- IDs have no database default: the app generates a UUIDv7, like for "organization".
CREATE TABLE "team" (
    "id" UUID NOT NULL,
    "organizationId" UUID NOT NULL,
    "name" TEXT NOT NULL,
    "createdAt" TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,

    CONSTRAINT "teamPkey" PRIMARY KEY ("id"),
    -- Target for the composite foreign key in "teamMember": "this team, in this organization".
    CONSTRAINT "teamIdOrganizationIdKey" UNIQUE ("id", "organizationId"),
    CONSTRAINT "teamOrganizationIdFkey"
        FOREIGN KEY ("organizationId") REFERENCES "organization" ("id") ON DELETE CASCADE,
    CONSTRAINT "teamNameLength"
        CHECK (char_length("name") BETWEEN 1 AND 50)
);

-- Team names are unique inside one organization, ignoring case ("Sales" and "sales" clash).
-- Also serves "list the teams of an organization".
CREATE UNIQUE INDEX "teamNameKey" ON "team" ("organizationId", lower("name"));

-- Which users belong to which team. A user can be in several teams of the same organization.
-- "organizationId" is repeated here so the database itself can check, with the two foreign keys below,
-- that the team and the member belong to the same organization.
CREATE TABLE "teamMember" (
    "teamId" UUID NOT NULL,
    "organizationId" UUID NOT NULL,
    "userId" TEXT NOT NULL,
    "createdAt" TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,

    CONSTRAINT "teamMemberPkey" PRIMARY KEY ("teamId", "userId"),
    -- Deleting a team deletes its member rows.
    CONSTRAINT "teamMemberTeamIdFkey"
        FOREIGN KEY ("teamId", "organizationId")
        REFERENCES "team" ("id", "organizationId") ON DELETE CASCADE,
    -- Only members of the organization can be in its teams. Leaving the organization, being removed from it,
    -- or deleting the account also removes the user from all of its teams.
    CONSTRAINT "teamMemberOrganizationMemberFkey"
        FOREIGN KEY ("organizationId", "userId")
        REFERENCES "organizationMember" ("organizationId", "userId") ON DELETE CASCADE
);

-- Lists the teams one user is in inside one organization, and finds the rows to remove
-- when that user leaves the organization.
CREATE INDEX "teamMemberOrganizationIdUserIdIdx" ON "teamMember" ("organizationId", "userId");
