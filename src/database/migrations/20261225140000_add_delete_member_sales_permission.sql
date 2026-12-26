-- Who may delete the sales of the organization's other members. Everyone can always delete their own.
-- The owner role has it automatically ("isOwner" means every permission).
-- No existing role gets it, and new organizations' default role doesn't either: owners turn it on themselves.
ALTER TYPE "organizationPermission" ADD VALUE 'delete_member_sales';
