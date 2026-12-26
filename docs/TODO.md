# Organizations TODO

## Next up (in this order)

- [ ] **Commit the uncommitted work.** Roles migration, membership helper, `GET /organizations`, `GET /organizations/{organization_id}/members`, the camelCase JSON change and `src/utils/`. Nothing of it is committed yet.
- [x] **`has_permission` method (I write it).** An `impl` block on `OrganizationMembership` (in `organizations_types.rs`) with a method that answers "may this member do X?": true for the owner (`is_owner`), otherwise whether the permission is in `permissions`. Then use it in `fetch_organization_members_endpoint.rs` instead of the inline `can_view_members` check, and in every endpoint after it.
- [x] **Change a member's role.** `PATCH /organizations/{organization_id}/members/{user_id}` with `{ "roleId": "..." }`. Needs `change_member_roles`; the owner role can't be given and the owner can't be moved (`OwnershipTransferRequired`).
- [x] **Remove a member.** `DELETE /organizations/{organization_id}/members/{user_id}`. Needs `remove_members`; the owner can't be removed (`OwnershipTransferRequired`), and neither can a team lead (`TeamLeadTransferRequired`).
- [x] **Transfer ownership** (decided 2026-12-17: exactly one owner per organization). `POST /organizations/{organization_id}/transfer-ownership` with `{ "userId": "..." }`: the owner picks a member, who becomes the owner; the old owner gets the default role, in one UPDATE statement. The only way the owner ever changes.

## Custom roles (decided 2026-12-15)

Organization owners can create their own roles, so roles become data (rows), not a fixed enum.
Permissions stay hardcoded: code can only check things it knows about.

- [x] Rewrote the uncommitted organizations migration in place (the tables were empty).
- [x] A new organization gets two roles: 'Owner' (`isOwner`, given to the creator) and 'Member' (`isDefault`, given to everyone who joins later, starts with no permissions).
- [x] Schema: `"organizationPermission"` enum, `"organizationRole"` table (`isOwner`, `isDefault`, name unique per organization ignoring case, one owner role and one default role per organization), `"organizationRolePermission"` table, `"organizationMember"."roleId"` with a composite foreign key to a role of the same organization.
- [x] Invitations have no role: accepting one gives the default role.
- [x] The owner role has every permission: it has no rows in `"organizationRolePermission"`; code treats `isOwner` as "allowed".
- [x] Deleting a role that members still have is blocked by the database trigger `organizationRoleBlockDeleteInUse` (constraint name `organizationRoleInUse`), which `From<sqlx::Error>` maps to `RoleInUse`.
- [x] `create_organization` creates both roles in the same statement.
- [x] Replaced `OrganizationDefaultRoles` with `OrganizationPermission`; added `OrganizationRole` and the role error variants.
- [x] Membership check helper: `check_organization_membership` returns `OrganizationMembership { role_id, is_owner, permissions }` or `NotAMember` (chose option 1: return the role, each endpoint checks what it needs).
- [x] Owner role can't be edited or deleted (`OwnerRoleLocked`), default role can't be deleted (`DefaultRoleRequired`): enforced in the role endpoints, not the database.
- [x] Roles endpoints: create, rename, change permissions, delete a custom role (blocked with `RoleInUse` while members still have it).
  - [x] List roles: `GET /organizations/{organization_id}/roles?page=1`, any member, brief info only (no permissions), owner role first, then default, then by name.
  - [x] All roles, no paging: `GET /organizations/{organization_id}/roles/all`, any member, same brief info and order, answers `{ "roles": [...] }`. For pickers like "Change role", which missed roles past the first page of 15 (added 2026-12-21).
  - [x] One role with its permissions: `GET /organizations/{organization_id}/roles/{role_id}`, any member (what the frontend loads when a role is clicked).
  - [x] Create a role: `POST /organizations/{organization_id}/roles` with `{ "name", "permissions" }`, needs `manage_roles`, answers 201 with `{ "roleId" }`.
  - [x] Update a role: `PATCH /organizations/{organization_id}/roles/{role_id}` with optional `name` and `permissions` (replaces the list), needs `manage_roles`, owner role locked (`OwnerRoleLocked`), answers 204.
  - [x] Delete a role: `DELETE /organizations/{organization_id}/roles/{role_id}`, needs `manage_roles`, owner role locked (`OwnerRoleLocked`), default role required (`DefaultRoleRequired`), `RoleInUse` while members have it, answers 204.

## Existing list

- [x] A membership check helper (see above).
- [x] `fetch_my_organizations`: `GET /organizations?page=1`, the caller's organizations with their role in each, offset pagination (added 2026-12-19).
- [x] Members: list them (`GET /organizations/{organization_id}/members`, offset pagination, sorted by name, needs `view_members`).
- [x] Members: change a role, remove one.
- [x] Invitations (decided 2026-12-18: valid 7 days, re-inviting renews an expired one, only existing platform users are invited, the email is sent on the background queue inside a transaction, the caller always gets 202).
  - [x] Create: `POST /organizations/{organization_id}/invitations` with `{ "email", "locale"? }`, needs `invite_members`. Only existing platform users get an email (no link since 2026-12-21: it says to accept in the app, Organizations → Invitations and requests); always answers 202 (work runs on the background queue), so registered emails can't be discovered.
  - [x] Accept: only in the app, `POST /me/invitations/{invitation_id}/accept` (the email link and `POST /invitations/{token}/accept` were removed 2026-12-21, with the `"tokenHash"` column), logged-in user whose email matches the invitation, joins with the default role (invitation marked accepted in the same statement), answers 200 with `{ "organizationId" }`.
  - [x] List pending: `GET /organizations/{organization_id}/invitations?page=1`, needs `invite_members`, open invitations newest first, expired ones included with `isExpired`.

## Join codes and join requests (next, not started)

Every organization gets a join code. A platform user who knows it (because an owner shared it) can ask to join on the
"Join Organization" page; someone with permission then accepts or declines the request. Accepting gives the default role.

**Decisions (2026-12-18):**
- [x] Who accepts/declines requests: a new `manage_join_requests` permission.
- [x] The code: 8 characters, uppercase letters and digits without look-alikes (no `0`/`O`, `1`/`I`), e.g. `K7QM4XPA`.
      The owner can regenerate it if it leaks; the old code stops working.
- [x] A wrong code answers 404 "no organization with this code" (guessing 8 characters is impractical with the rate limit).

**Database (one new migration):**
- [x] `"organization"."joinCode"`: unique, made by the database function `"organizationGenerateJoinCode"()` as the column default,
      so existing organizations got one and `create_organization` needs no change. Regenerating is `SET "joinCode" = DEFAULT`.
- [x] New table `"organizationJoinRequest"` (`status` pending/accepted/declined, `decidedBy`, `decidedAt`); one pending request per user per organization, asking again after a decline is allowed.
- [x] New permission value `'manage_join_requests'` (Rust: `OrganizationPermission::ManageJoinRequests`).

**Functions (names agreed 2026-12-18):**

| Action | Function (where) | Route |
|---|---|---|
| Ask to join with a code (done, answers 201) | `request_to_join_organization` (`mutations/`) | `POST /organizations/join` with `{ "joinCode": "..." }` |
| List an organization's pending requests (done, oldest first) | `fetch_organization_join_requests` (`queries/`) | `GET /organizations/{organization_id}/join-requests?page=1` |
| Accept one (done, joins with the default role, answers 204) | `accept_organization_join_request` (`mutations/`) | `POST /organizations/{organization_id}/join-requests/{request_id}/accept` |
| Decline one (done, answers 204) | `decline_organization_join_request` (`mutations/`) | `POST /organizations/{organization_id}/join-requests/{request_id}/decline` |
| Make a new code (done, needs `edit_organization`, answers 200 with `{ "joinCode" }`) | `regenerate_organization_join_code` (`mutations/`) | `POST /organizations/{organization_id}/join-code/regenerate` |

- [x] **Read the current join code.** (done, query `fetch_organization_join_code`) `GET /organizations/{organization_id}/join-code`, needs `edit_organization`, answers `{ "joinCode" }`. Without it the frontend can only show the code right after regenerating.

Each endpoint is the function name plus `_endpoint`. Accept and decline are separate `POST` actions (like transfer ownership),
and `accept_organization_join_request` mirrors `accept_my_organization_invitation`.

## Delete (archive) and restore an organization (decided 2026-12-19, done)

Deleting archives the organization; the owner can restore it for 30 days (`ORGANIZATION_RESTORE_WINDOW_IN_DAYS`),
then a daily cron deletes it with all its data.

- [x] Migration: `"organization"."archivedAt"` (NULL = active) and a partial index for the cron.
- [x] Archive: `DELETE /organizations/{organization_id}`, owner only, answers 204, records an `organization.archived` audit event.
- [x] Restore: `POST /organizations/{organization_id}/restore`, owner only, answers 204, 409 if not archived or the 30 days are over, records `organization.restored`.
- [x] Hidden while archived: `check_organization_membership` treats it as missing (every member endpoint answers 404), its join code and invitations stop working.
- [x] `GET /organizations`: the owner still sees an archived organization, with `archivedAt` and `deletesAt` (for the Restore button); other members don't see it.
- [x] Daily cron in `crons.rs`: `delete_expired_archived_organizations`.

## Leave an organization (done)

- [x] A member leaves on their own: `POST /organizations/{organization_id}/leave`, answers 204. The owner can't leave (must transfer ownership first, `OwnershipTransferRequired`, 409), and neither can a team lead (`TeamLeadTransferRequired`, 409).

## Edit an organization (decided 2026-12-19, done)

- [x] Rename: `PATCH /organizations/{organization_id}` with `{ "name": "..." }`, needs `edit_organization`, answers 204. Same name rules as creating. The slug can never be edited.

## Read one organization (added 2026-12-19, done)

- [x] `GET /organizations/{organization_id}`: any member, the organization plus the caller's role and permissions (`fetch_organization`).

## Gaps found 2026-12-19 (done)

- [x] Revoke a pending invitation: `DELETE /organizations/{organization_id}/invitations/{invitation_id}`, `invite_members`, 204.
- [x] "My invitations": `GET /me/invitations?page=1` (only ones that can still be accepted), `POST /me/invitations/{invitation_id}/accept` (200 `{ "organizationId" }`), `POST /me/invitations/{invitation_id}/decline` (204, deletes it).
- [x] "My join requests": `GET /me/join-requests?page=1` (all statuses), `POST /me/join-requests/{request_id}/cancel` (204, deletes a pending one).

## Teams (decided 2026-12-23)

The organization's owner can do anything in the organization, including in teams they are not in.
Other members see only the teams they are in, unless their role has the `view_all_teams` permission. It only allows viewing, not managing, and no role has it by default. A team someone may not see answers 404 everywhere, the same as a missing one (deleting answers 403 for any id, because only the owner can do it).
Every team always has a lead, so the lead can't be removed or leave before someone else becomes the lead.

- [x] Create a team: `POST /organizations/{organization_id}/teams`, owner only.
- [x] Transfer the lead: `POST /organizations/{organization_id}/teams/{team_id}/transfer-lead`, the lead or the owner. The new lead must be in the team.
- [x] Add a member: `POST /organizations/{organization_id}/teams/{team_id}/members` with `{ "userId": "..." }`, the lead or the owner, answers 201. The user must already be in the organization.
- [x] List teams: `GET /organizations/{organization_id}/teams?page=1`, any member of the organization: only the teams they are in, or every team with `view_all_teams`. Sorted by name, each with its lead, `memberCount` and `isMember` (is the caller in it).
- [x] List a team's members: `GET /organizations/{organization_id}/teams/{team_id}/members?page=1&search=og`, anyone in the team or with `view_all_teams`, the lead first. The optional search looks at the start of the name, never the email. No emails: seeing those needs `view_members`. `canManageTeam` is true for the lead and the owner, so the app doesn't need a second request to know it.
- [x] Remove a member: `DELETE /organizations/{organization_id}/teams/{team_id}/members/{user_id}`, the lead or the owner. The lead can't be removed. (`LeadTransferRequired`, 409)
- [x] Leave a team: `POST /organizations/{organization_id}/teams/{team_id}/leave`, any team member except the lead.
- [x] Update a team: `PATCH /organizations/{organization_id}/teams/{team_id}` with optional `name` and `description` (a blank description removes it), the lead or the owner.
- [x] Team description: optional, at most 100 characters, set when creating or updating, returned with the team.
- [x] Delete a team: `DELETE /organizations/{organization_id}/teams/{team_id}`, owner only. Its member rows are deleted too. Records a `team.deleted` audit event.
- [x] Read one team: `GET /organizations/{organization_id}/teams/{team_id}`, anyone in the team or with `view_all_teams`. For opening a team's page directly from a link. Also `canManageTeam` (true for the lead and the owner) and `canLeaveTeam` (true for anyone in the team except the lead), so the app doesn't repeat those rules.
- [x] List the teams you lead: `GET /me/led-teams`, in all your organizations except archived ones, each with its organization's id and name. For the Delete account page: these are the teams that block deleting the account.
- [x] Pick who to add: `GET /organizations/{organization_id}/teams/{team_id}/members-not-in-team?page=1&search=og`, lists the organization's members who are not in the team yet (name and picture only), the lead or the owner. The normal members list needs `view_members`, which a lead may not have.
- [x] New permission value `'view_all_teams'` (Rust: `OrganizationPermission::ViewAllTeams`): see every team, also the ones you are not in.

## Sales

Any member of the organization can record their own sales. Tables: `"sale"` and `"saleField"` (the custom fields an organization adds to the page).

- [x] Tables: migration `create_sales`.
- [x] An organization's currency: `"USD"` (default) or `"EUR"`, picked when creating it, returned by `GET /organizations/{organization_id}`.
- [x] What the Record a Sale page can pick from: `GET /me/sale-organizations`, the user's organizations with their currency and the user's own teams there.
- [x] Record a sale: `POST /organizations/{organization_id}/sales` with `{ "amount": 1250, "teamId": "..." }`, any member. The amount is in cents. The team can only be missing if the user is in none.
- [x] Custom fields ("Manage sale fields"), with `edit_organization`: `GET` and `POST /organizations/{organization_id}/sale-fields`, `PATCH` and `DELETE .../sale-fields/{field_id}`, `PUT .../sale-fields/order`. At most 10, names unique. The amount and the team are part of every sale, not custom fields, so they can't be changed or deleted.
- [x] Custom fields in a sale: `GET /me/sale-organizations` returns them, `POST .../sales` takes and checks the answers (`"fields": { "<field id>": "Ana" }`), and a member's sales return them.
- [x] New permission value `'view_member_sales'` (Rust: `OrganizationPermission::ViewMemberSales`): see other members' sales. No role has it by default.
- [x] List one member's sales: `GET /organizations/{organization_id}/members/{user_id}/sales?page=1`. Optional: `from` and `to` (times, at most 366 days apart), `teamId`, `sort` (`newest`, `oldest`, `highest_amount`, `lowest_amount`). Also returns `totalAmount` (the sum of all matching sales), `teams` (for the team filter) and `memberName` (for the page's title). Your own always, another member's with `view_member_sales`. `GET /organizations/{organization_id}/members/{user_id}` says it as `canViewSales`.
- [x] List one team's sales: `GET /organizations/{organization_id}/teams/{team_id}/sales?page=1`, the same `from`, `to` and `sort` as a member's sales, also with `totalAmount`, and `teamName` for the page's title. For the team's lead and anyone with `view_member_sales`; `GET /organizations/{organization_id}/teams/{team_id}` says it as `canViewSales`. Includes sales of people who left the team.
- [x] List every sale of the organization: `GET /organizations/{organization_id}/sales?page=1`, with `view_member_sales`. The same `from`, `to`, `teamId` and `sort` as a member's sales, also with `totalAmount`, `teams` (for the team filter) and `organizationName` (for the page's title).
- [x] Compare with an earlier period: the three sales lists take an optional `previousFrom` and `previousTo` and then return `previousTotal` and `previousTotalAmount` with the same filters (both null without it). The app picks the period (for "Today": yesterday until the same time) and works out the percentage.
- [x] What was sold on each day, for a chart: `GET /organizations/{organization_id}/sales/daily-totals?from=...&to=...&timeZone=Europe/Belgrade`, optional `userId`. Your own always, everyone's or another member's with `view_member_sales`. Only days that have sales; the app fills in the others with 0.
- [x] New permission value `'delete_member_sales'` (Rust: `OrganizationPermission::DeleteMemberSales`): delete other members' sales. No role has it by default.
- [x] Delete a sale: `DELETE /organizations/{organization_id}/sales/{sale_id}`, your own always, another member's with `delete_member_sales`. Every sale in the three lists says it as `canDelete`. Records a `sale.deleted` audit event.

## Leaderboards (decided 2026-12-26)

A monthly ranking of one team's members, by the sales recorded for that team. Everyone in the team competes.
Every team has exactly one leaderboard, created together with the team. It has no lead of its own: the team's lead and the organization's owner run it.
It has one ranking, by money or by number of sales (`metric`), and its prize goes by the same one.
One thing at a time: finish one item before starting the next.

- [x] Tables: `"leaderboard"`, `"leaderboardAward"` (who won which prize) and `"organizationMonthClose"` (months whose prizes were already given out). Migrations `create_leaderboards` and `one_leaderboard_per_team`.
- [x] Folder structure: `src/features/leaderboards/`. Every file is still empty, except the `mod.rs` files.
- [x] Creating a team also creates its leaderboard, named after the team, by money (`create_team`).
- [x] **An organization's time zone.** It decides when a month starts and ends, the same for every member. Set when creating the organization, and can't be changed later (that would shift past months' rankings).
  - [x] Migration `add_organization_time_zone`: `"organization"."timeZone"`, a name like `Europe/Belgrade`.
  - [x] Config in `src/utils/time_zones/time_zones_config.rs`: `DEFAULT_TIME_ZONE` (America/New_York, also the default in the database). The short list to pick from is only in the app.
  - [x] `POST /organizations` takes `timeZone` (the default when missing) and refuses one that doesn't exist.
  - [x] `GET /organizations/{organization_id}` returns `timeZone`.
  - [x] App: a time zone select when creating an organization, next to the name and the currency.
- [x] See a leaderboard: one month's ranking by its `metric` (`fetch_team_leaderboard`), `GET /organizations/{organization_id}/teams/{team_id}/leaderboard?page=1`, optional `month`.
  Opened from the "Check Team Leaderboard" card on the team's page, so there is no list of leaderboards.
  Who can see it (decided 2026-12-26): anyone in the team, anyone with `view_all_teams`, and the organization's owner. The same people who can see the team.
  - [x] The types, the errors, and the SQL in `get_team_leaderboard` and `get_leaderboard_standings`.
  - [x] `fetch_team_leaderboard`, the endpoint and the route.
- [x] Edit a leaderboard: `PATCH /organizations/{organization_id}/teams/{team_id}/leaderboard` with optional `name`, `metric` and `rewards`, the team's lead or the owner (`update_leaderboard`). The edit form is filled from the GET above, which says who can edit as `canEditLeaderboard`.
  Only first place can get a prize (decided 2026-12-26). To also offer 2nd and 3rd: `LEADERBOARD_REWARD_PLACES` in `leaderboards_config.rs`.
- [x] Give out the prizes when a month ends in the organization's time zone (`award_leaderboard_prizes`, run every hour by a cron in `crons.rs`).
  If members tie for first place, they all win the prize (decided 2026-12-26). Nobody wins without a sale.
- [x] Show winners the prizes they haven't seen yet, once: `GET /me/leaderboard-awards/unseen` (`fetch_my_unseen_awards`), then `POST /me/leaderboard-awards/seen` with `{ "awardIds": [...] }` (`mark_my_awards_seen`).
  - [ ] App: the "you won" message.
- [x] Show who won in past months: `winners` in `GET .../leaderboard?month=...`.
- [x] Protect finished months: a sale can't be deleted once its team's prize for that month was given out (409, and `canDelete` is false). The rule is the database function `"saleMonthIsAwarded"`.
- [x] **The organization's leaderboard** (decided 2026-12-26): ranks the organization's teams against each other. The prize goes to the lead of the winning team. Migration `create_organization_leaderboards`.
  It is a row of `"leaderboard"` without a team, one per organization, created together with it (`create_organization`).
  - [x] See it: `GET /organizations/{organization_id}/leaderboard?page=1`, optional `month`. Every member can. All sales recorded for a team count. `canOpen` on each team says if the caller may open it.
  - [x] Edit it: `PATCH /organizations/{organization_id}/leaderboard`, only the owner.
  - [x] Give out its prize: the same cron as for the teams (`award_leaderboard_prizes`). Teams tied for first all win.
  - [ ] App: the page, its edit form, and `teamName` in the "you won" message.
