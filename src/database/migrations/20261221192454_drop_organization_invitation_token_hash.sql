-- Invitation emails no longer contain a link: invitations are accepted only in the app
-- (Organizations → Invitations and requests, POST /me/invitations/{invitation_id}/accept), by the invitation's id.
-- So the link's token is no longer made, and its hash has nothing left to look up.
-- Dropping the column also drops its unique constraint "organizationInvitationTokenHashKey".
ALTER TABLE "organizationInvitation" DROP COLUMN "tokenHash";
