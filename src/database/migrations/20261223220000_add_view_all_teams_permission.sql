-- Who may see every team of the organization, also the ones they are not in. Without it a member sees only their own teams.
-- It only allows viewing, not managing a team. The owner role has it automatically ("isOwner" means every permission).
-- No existing role gets it, and new organizations' default role doesn't either: owners turn it on themselves.
ALTER TYPE "organizationPermission" ADD VALUE 'view_all_teams';
