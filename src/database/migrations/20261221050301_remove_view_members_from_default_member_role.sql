-- One-time cleanup: organizations made before this change gave their default 'Member' role (isDefault)
-- the 'view_members' permission. New organizations no longer do (see create_organization.rs).
-- Deletes the 'view_members' row from "organizationRolePermission" for every default role, in every organization.
-- Other roles and other permissions are not touched. Returns nothing.
DELETE FROM "organizationRolePermission"
WHERE "permission" = 'view_members'
    AND "roleId" IN (
        SELECT "id" FROM "organizationRole" WHERE "isDefault" = TRUE
    );
