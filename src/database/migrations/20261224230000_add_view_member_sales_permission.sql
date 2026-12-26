-- Who may see the sales of the organization's other members. Everyone always sees their own.
-- The owner role has it automatically ("isOwner" means every permission).
-- No existing role gets it, and new organizations' default role doesn't either: owners turn it on themselves.
ALTER TYPE "organizationPermission" ADD VALUE 'view_member_sales';
