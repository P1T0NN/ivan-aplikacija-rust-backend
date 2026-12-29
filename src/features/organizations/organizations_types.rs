use chrono::{DateTime, Utc};
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use garde::Validate;

use crate::features::{
    subscriptions::subscriptions_types::{LockReason, LocksAtReason, NewOrganizationAccess},
    translations::translations_types::Locale, user::user_types::UserId,
    validation::utils::validate_slug::validate_slug,
};

// Maps to the Postgres enum "organizationPermission": the fixed list of things a role can allow.
// Quotes are part of the name: sqlx looks it up like unquoted SQL, which Postgres would lowercase.
// rename_all = "snake_case": ViewMembers <-> 'view_members' (in the database and in JSON).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[sqlx(type_name = "\"organizationPermission\"", rename_all = "snake_case")]
#[serde(rename_all = "snake_case")]
pub enum OrganizationPermission {
    ViewMembers,
    InviteMembers,
    RemoveMembers,
    ChangeMemberRoles,
    ManageRoles,
    EditOrganization,
    ManageJoinRequests,
    ViewAllTeams,
    ViewMemberSales,
    DeleteMemberSales
}
pub type OrganizationPermissions = Vec<OrganizationPermission>;

// Maps to the Postgres enum "organizationCurrency": the currency an organization records its sales in.
// rename_all = "UPPERCASE": Usd <-> 'USD' (in the database and in JSON).
// Default: USD when the request doesn't send one.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[sqlx(type_name = "\"organizationCurrency\"", rename_all = "UPPERCASE")]
#[serde(rename_all = "UPPERCASE")]
pub enum OrganizationCurrency {
    #[default]
    Usd,
    Eur
}

// One row of "organizationRole". The owner role has every permission (no rows in
// "organizationRolePermission"); the default role is the one new members get.
#[derive(Debug, Serialize, sqlx::FromRow)]
#[sqlx(rename_all = "camelCase")]
#[serde(rename_all = "camelCase")]
pub struct OrganizationRole {
    pub id: Uuid,
    pub organization_id: Uuid,
    pub name: String,
    pub is_owner: bool,
    pub is_default: bool,
    pub created_at: DateTime<Utc>
}
pub type OrganizationRoles = Vec<OrganizationRole>;

// FromRow + camelCase: column "createdAt" fills field created_at.
#[derive(Debug, Serialize, sqlx::FromRow)]
#[sqlx(rename_all = "camelCase")]
#[serde(rename_all = "camelCase")]
pub struct Organization {
    pub id: Uuid,
    pub name: String,
    pub slug: String,
    pub created_at: DateTime<Utc>
}
pub type Organizations = Vec<Organization>;

#[derive(Debug, Serialize, sqlx::FromRow)]
#[sqlx(rename_all = "camelCase")]
#[serde(rename_all = "camelCase")]
pub struct OrganizationMember {
    pub organization_id: Uuid,
    pub user_id: UserId,
    pub role_id: Uuid,
    pub created_at: DateTime<Utc>
}
pub type OrganizationMembers = Vec<OrganizationMember>;

// One member in an organization's member list: the user's profile plus their role.
// Filled by query_as! in fetch_organization_members.rs, which matches the query's column aliases to the field names
// (no FromRow or #[sqlx(...)] needed). Serialize + camelCase: sent to the client as JSON ("joinedAt", "isOwner", ...).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OrganizationMemberListItem {
    pub user_id: UserId,
    pub name: String,
    pub email: String,
    pub image: Option<String>,
    pub role_id: Uuid,
    pub role_name: String,
    pub is_owner: bool,
    pub joined_at: DateTime<Utc>
}
pub type OrganizationMemberListItems = Vec<OrganizationMemberListItem>;

// The response of GET /organizations/{organization_id}/members/{user_id}: the same fields as OrganizationMemberListItem,
// plus what the caller may do to this member, so the app knows which buttons to show:
// `can_change_role`: the caller has change_member_roles, and this member is not the owner. Also true on the caller's own page.
// `can_transfer_ownership`: the caller is the owner, and this member is someone else.
// `can_remove`: the caller has remove_members, and this member is someone else and not the owner.
// `can_leave`: this member is the caller, and they are not the owner.
// `can_view_sales`: this member is the caller, or the caller has view_member_sales (see fetch_sales_for_member).
// Built in fetch_organization_member.rs (the flags come from the caller's membership, the rest from its query).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OrganizationMemberDetails {
    pub user_id: UserId,
    pub name: String,
    pub email: String,
    pub image: Option<String>,
    pub role_id: Uuid,
    pub role_name: String,
    pub is_owner: bool,
    pub joined_at: DateTime<Utc>,
    pub can_change_role: bool,
    pub can_transfer_ownership: bool,
    pub can_remove: bool,
    pub can_leave: bool,
    pub can_view_sales: bool
}

// The query string of GET /organizations/{organization_id}/members?page=1&search=og&sort=name.
// `page`: one-based page number; calculate_offset_pagination rejects anything below 1 with a "page" validation error.
// `search`: optional. Keeps members whose name or email STARTS WITH it, ignoring upper/lowercase
// ("og" finds "Ognjen", "n" and "oga" don't). Missing or only spaces means no filter. At most 100 characters.
// `sort`: optional, `name` when missing (see OrganizationMembersSort).
#[derive(Deserialize, Validate)]
#[serde(rename_all = "camelCase")]
pub struct FetchOrganizationMembersQuery {
    #[garde(skip)]
    pub page: i32,
    #[garde(length(chars, max = 100))]
    pub search: Option<String>,
    #[serde(default)]
    #[garde(skip)]
    pub sort: OrganizationMembersSort,
}

// The order of the members list, from `?sort=`. Values are snake_case strings: "name", "newest", "oldest", "role".
// Every order ends with name, then user id, so members that tie keep a fixed order and never jump between pages.
// - Name: A to Z by name (the default).
// - Newest: newest member first (by join date).
// - Oldest: oldest member first.
// - Role: the owner first, then the other members grouped by role name A to Z.
// An unknown value (for example "?sort=age") is rejected as an invalid query string.
#[derive(Debug, Default, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OrganizationMembersSort {
    #[default]
    Name,
    Newest,
    Oldest,
    Role,
}

// The response of GET /organizations/{organization_id}/members: one page of members plus offset pagination info.
// `total` counts every member that matches `?search=` (every member when there is no search); `next_page` is null on the last page.
// `has_pending_join_requests`: true if the organization has at least one pending join request (the same ones
// GET /organizations/{organization_id}/join-requests lists). Always false when the caller lacks manage_join_requests.
// `has_pending_invitations`: true if the organization has at least one invitation that is not accepted and not expired.
// Always false when the caller lacks invite_members. Expired invitations don't count here, though the
// pending-invitations list still shows them (marked as expired).
// Both flags ignore search, sort and page: they are the same on every page.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FetchOrganizationMembersResponse {
    pub members: OrganizationMemberListItems,
    pub total: i64,
    pub page_size: i64,
    pub next_page: Option<i32>,
    pub has_pending_join_requests: bool,
    pub has_pending_invitations: bool
}

// What fetch_organization_members returns: one page of members, the number of members matching the search
// (every page), and the two flags above. The endpoint copies it into FetchOrganizationMembersResponse
// together with the pagination fields.
pub struct OrganizationMembersPage {
    pub members: OrganizationMemberListItems,
    pub total: i64,
    pub has_pending_join_requests: bool,
    pub has_pending_invitations: bool
}

// One role with its permissions: the response of GET /organizations/{organization_id}/roles/{role_id}.
// Filled by query_as! in fetch_organization_role.rs, which matches the query's column aliases to the field names.
// The owner role's `permissions` is always empty: `is_owner` already means every permission,
// so the frontend should show it as "all permissions".
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OrganizationRoleDetails {
    pub id: Uuid,
    pub name: String,
    pub is_owner: bool,
    pub is_default: bool,
    pub created_at: DateTime<Utc>,
    pub permissions: OrganizationPermissions
}

// The JSON body of POST /organizations/{organization_id}/roles:
// { "name": "Moderator", "permissions": ["view_members", "remove_members"] }.
// `chars` counts characters like Postgres char_length (the database allows 1 to 50: "organizationRoleNameLength").
// `permissions` has no garde rules: serde already rejects any value that is not one of OrganizationPermission,
// and an empty list is allowed (a role that can do nothing yet). Sending a permission twice is harmless.
#[derive(Deserialize, Validate)]
#[serde(rename_all = "camelCase")]
pub struct CreateOrganizationRoleRequest {
    #[garde(length(chars, min = 1, max = 50))]
    pub name: String,
    #[garde(skip)]
    pub permissions: OrganizationPermissions
}

// The JSON body of PATCH /organizations/{organization_id}/roles/{role_id}: both fields are optional.
// { "name": "Moderators" } renames, { "permissions": [...] } replaces the whole permission list, both do both.
// A missing field (or null) leaves that part as it is; "permissions": [] removes every permission.
// garde checks `name` only when it is there; `chars` counts characters like Postgres char_length (1 to 50).
#[derive(Deserialize, Validate)]
#[serde(rename_all = "camelCase")]
pub struct UpdateOrganizationRoleRequest {
    #[garde(length(chars, min = 1, max = 50))]
    pub name: Option<String>,
    #[garde(skip)]
    pub permissions: Option<OrganizationPermissions>
}

// The response of POST /organizations/{organization_id}/roles: the new role's id,
// so the frontend can open it (GET /organizations/{organization_id}/roles/{role_id}).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateOrganizationRoleResponse {
    pub role_id: Uuid
}

// The query string of GET /organizations/{organization_id}/roles?page=1.
// One-based page number; calculate_offset_pagination rejects anything below 1 with a "page" validation error.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FetchOrganizationRolesQuery {
    pub page: i32
}

// The response of GET /organizations/{organization_id}/roles: one page of roles (brief info, no permissions)
// plus offset pagination info. `total` counts every role of the organization; `next_page` is null on the last page.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FetchOrganizationRolesResponse {
    pub roles: OrganizationRoles,
    pub total: i64,
    pub page_size: i64,
    pub next_page: Option<i32>
}

// The response of GET /organizations/{organization_id}/roles/all: every role of the organization
// (brief info, no permissions), without paging. For pickers like "Change role".
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FetchAllOrganizationRolesResponse {
    pub roles: OrganizationRoles
}

// One organization the caller owns, in GET /me/owned-organizations. Filled by query_as! in
// fetch_my_owned_organizations.rs. `is_archived`: deleted but still restorable. It does not block deleting
// the account, but deleting the account deletes it for good (it can't be restored without its owner).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OwnedOrganization {
    pub id: Uuid,
    pub name: String,
    pub is_archived: bool
}

// The response of GET /me/owned-organizations: every organization the caller owns, without paging.
// The account can be deleted when every listed organization is archived (or the list is empty).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FetchMyOwnedOrganizationsResponse {
    pub organizations: Vec<OwnedOrganization>
}

// Filled by query_as! in check_organization_membership.rs. query_as! matches the query's column
// aliases ("role_id!", "is_owner!", "permissions!") to the field names, so no #[sqlx(...)] attribute is needed.
// The owner role's `permissions` is always empty: `is_owner` already means every permission.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OrganizationMembership {
    pub role_id: Uuid,
    pub is_owner: bool,
    pub permissions: OrganizationPermissions
}

impl OrganizationMembership {
    // NOTE FOR ME: &self here is same as self: &Self, it is valid
    pub fn has_permission(&self, permission: OrganizationPermission) -> bool {
        self.is_owner || self.permissions.contains(&permission)
    }
}

#[derive(Debug, Serialize, sqlx::FromRow)]
#[sqlx(rename_all = "camelCase")]
#[serde(rename_all = "camelCase")]
pub struct OrganizationInvitation {
    pub id: Uuid,
    pub organization_id: Uuid,
    pub email: String,
    pub invited_by: UserId,
    pub expires_at: DateTime<Utc>,
    pub accepted_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>
}

// One item of "my organizations": an organization plus the logged-in user's role in it.
// Built in fetch_my_organizations.rs, from its query and from what get_users_subscription_access says. Serialize: the endpoint sends it to the client as JSON.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MyOrganization {
    pub id: Uuid,
    pub name: String,
    pub slug: String,
    pub created_at: DateTime<Utc>,
    pub role_id: Uuid,
    pub role_name: String,
    pub is_owner: bool,
    // Both null for an active organization. For an archived (deleted) one, which only its owner sees in this list:
    // when it was archived, and when the daily cron deletes it for good unless the owner restores it first.
    pub archived_at: Option<DateTime<Utc>>,
    pub deletes_at: Option<DateTime<Utc>>,
    // True: it isn't paid for, so nobody can open it. Always false for an archived one, and while payments are off.
    pub is_locked: bool,
    // For the text members see on a locked one: "Contact {ownerName}".
    pub owner_name: Option<String>,
    // Only for the owner, null for everyone else: members must not learn that it is about money.
    // Why it is locked, and when and why an open one will lock if nobody pays (the last two are always null together).
    pub lock_reason: Option<LockReason>,
    pub locks_at: Option<DateTime<Utc>>,
    pub locks_at_reason: Option<LocksAtReason>
}
pub type MyOrganizations = Vec<MyOrganization>;

// The response of GET /organizations/{organization_id}: the organization plus the caller's role in it.
// `permissions` is what the caller's role allows, so the frontend can show only the buttons the caller may use;
// for the owner it is empty, because `is_owner` already means every permission.
// Filled by query_as! in fetch_organization.rs (all fields except `permissions`, which comes from the membership check).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OrganizationDetails {
    pub id: Uuid,
    pub name: String,
    pub slug: String,
    pub currency: OrganizationCurrency,
    // The name of the time zone its months follow, like "Europe/Belgrade".
    pub time_zone: String,
    pub created_at: DateTime<Utc>,
    pub role_id: Uuid,
    pub role_name: String,
    pub is_owner: bool,
    pub permissions: OrganizationPermissions
}

// What fetch_my_organizations returns: one page of organizations, the total, the two yes/no flags, and what the
// user's next organization would get.
// Named fields instead of a tuple, so the two bools can't be mixed up. Not sent as JSON itself: the endpoint
// copies it into FetchMyOrganizationsResponse together with the pagination fields.
pub struct MyOrganizationsPage {
    pub organizations: MyOrganizations,
    pub total: i64,
    pub has_pending_join_request: bool,
    pub has_pending_invitation: bool,
    pub new_organization_access: NewOrganizationAccess
}

// The query string of GET /organizations?page=1.
// One-based page number; calculate_offset_pagination rejects anything below 1 with a "page" validation error.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FetchMyOrganizationsQuery {
    pub page: i32
}

// The response of GET /organizations: one page of the caller's organizations plus offset pagination info.
// `total` counts every organization in the list; `next_page` is null on the last page.
// `has_pending_join_request`: true if the caller asked to join at least one organization with a join code and nobody
// has accepted or declined it yet (the list itself only has organizations the caller already belongs to).
// The same on every page. The requests themselves are listed by GET /me/join-requests.
// `has_pending_invitation`: true if someone invited the caller's email to an organization and the caller can still
// accept it (not expired, organization not deleted, not already a member). Listed by GET /me/invitations.
// `new_organization_access`: what the next organization the caller creates would get, so the app can say it before they
// create one. The same on every page. Only a preview: POST /organizations decides.
// `trial_in_days`: how long a free trial lasts (ORGANIZATION_TRIAL_IN_DAYS), so the app doesn't keep its own copy.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FetchMyOrganizationsResponse {
    pub organizations: MyOrganizations,
    pub total: i64,
    pub page_size: i64,
    pub next_page: Option<i32>,
    pub has_pending_join_request: bool,
    pub has_pending_invitation: bool,
    pub new_organization_access: NewOrganizationAccess,
    pub trial_in_days: i64
}

// The JSON body of POST /organizations/{organization_id}/transfer-ownership: { "userId": "..." }, the member who becomes owner.
// No garde rules: any text is a possible user id, and whether it is a member is checked against the database.
#[derive(Deserialize, Validate)]
#[serde(rename_all = "camelCase")]
pub struct TransferOrganizationOwnershipRequest {
    #[garde(skip)]
    pub user_id: UserId
}

// The JSON body of PATCH /organizations/{organization_id}/members/{user_id}: { "roleId": "..." }.
// A Uuid has no garde rules (serde already rejects anything that is not a UUID), so the field is skipped.
// Whether the role exists in this organization is checked against the database by the endpoint.
#[derive(Deserialize, Validate)]
#[serde(rename_all = "camelCase")]
pub struct UpdateOrganizationMemberRoleRequest {
    #[garde(skip)]
    pub role_id: Uuid
}

// 2 to 57 characters. Max 57 so the slug always fits the database's 64-character limit:
// validate_slug only allows characters that become at most one slug character,
// so the slug is at most 57 + 7 ("-" and the 6-character random suffix) = 64.
// (The database itself allows names up to 100: "organizationNameLength".)
// `chars` counts characters like Postgres char_length; without it garde counts bytes, so "Čačak" would be 7, not 5.
// custom(validate_slug): letters, digits, spaces and hyphens, at least one letter or digit (rules in validate_slug.rs).
// `currency`: "USD" or "EUR", USD when missing. serde already limits it to these, so garde has nothing left to check.
// `time_zone`: the time zone the organization's months follow, like "Europe/Belgrade". None when missing or null, which
// means DEFAULT_TIME_ZONE. chrono-tz's `Tz` only accepts names that exist, so any other text is refused by serde.
#[derive(Deserialize, Validate)]
#[serde(rename_all = "camelCase")]
pub struct CreateOrganizationRequest {
    #[garde(length(chars, min = 2, max = 57), custom(validate_slug))]
    pub name: String,
    #[garde(skip)]
    #[serde(default)]
    pub currency: OrganizationCurrency,
    #[garde(skip)]
    pub time_zone: Option<Tz>
}

// The response of POST /organizations: the new organization's id, and if it has to be paid for before anyone can open it.
// `needs_payment` is false if payments are off, or if the organization got the user's free trial.
// `trial_ends_at`: when that trial ends. None if it got no trial: payments are off, or `needs_payment` is true.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateOrganizationResponse {
    pub organization_id: Uuid,
    pub needs_payment: bool,
    pub trial_ends_at: Option<DateTime<Utc>>,
}

// The JSON body of PATCH /organizations/{organization_id}: { "name": "..." }. Only the name can change; the slug never does.
// Same rules as CreateOrganizationRequest, so a renamed organization follows the same naming rules as a new one:
// 2 to 57 characters (`chars` counts characters, not bytes), and custom(validate_slug): letters, digits, spaces and
// hyphens, at least one letter or digit (rules in validate_slug.rs).
#[derive(Deserialize, Validate)]
#[serde(rename_all = "camelCase")]
pub struct UpdateOrganizationRequest {
    #[garde(length(chars, min = 2, max = 57), custom(validate_slug))]
    pub name: String
}

// The JSON body of POST /organizations/{organization_id}/invitations: { "email": "...", "locale": "en" }.
// 254 characters is the longest email address the email standard allows.
// `locale` is the language of the invitation email. Missing or unknown falls back to English (see `Locale`);
// serde already limits it to known languages, so garde has nothing left to check.
#[derive(Deserialize, Validate)]
#[serde(rename_all = "camelCase")]
pub struct CreateOrganizationInvitationRequest {
    #[garde(email, length(max = 254))]
    pub email: String,
    #[serde(default)]
    #[garde(skip)]
    pub locale: Locale
}

// The payload of the "invite_user_by_email" job, saved as JSON in "job"."payload" by create_organization_invitation
// and read back by dispatch_job. `email` is what the inviter typed: it may belong to no account.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InviteUserByEmailJob {
    pub inviter_id: UserId,
    pub organization_id: Uuid,
    pub email: String,
    pub locale: Locale,
}

// The JSON body of POST /organizations/join: { "joinCode": "K7QM4XPA" }, the code an owner shared.
// `chars` counts characters; every join code is exactly 8. Lowercase is accepted (the mutation uppercases it),
// so a code typed as "k7qm4xpa" still works. Whether an organization has this code is checked against the database.
#[derive(Deserialize, Validate)]
#[serde(rename_all = "camelCase")]
pub struct RequestToJoinOrganizationRequest {
    #[garde(length(chars, min = 8, max = 8))]
    pub join_code: String
}

// The response of POST /organizations/{organization_id}/join-code/regenerate: the organization's new join code,
// so the frontend can show it right away. The old code stops working.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OrganizationJoinCodeResponse {
    pub join_code: String
}

// Maps to the Postgres enum "organizationJoinRequestStatus". Quotes are part of the name (see OrganizationPermission).
// rename_all = "snake_case": Pending <-> 'pending' (in the database and in JSON).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[sqlx(type_name = "\"organizationJoinRequestStatus\"", rename_all = "snake_case")]
#[serde(rename_all = "snake_case")]
pub enum OrganizationJoinRequestStatus {
    Pending,
    Accepted,
    Declined
}

// One of the caller's own join requests in GET /me/join-requests: which organization, where it stands, and when.
// Filled by query_as! in fetch_my_organization_join_requests.rs. `decided_at` is null while pending.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MyOrganizationJoinRequest {
    pub id: Uuid,
    pub organization_id: Uuid,
    pub organization_name: String,
    pub status: OrganizationJoinRequestStatus,
    pub created_at: DateTime<Utc>,
    pub decided_at: Option<DateTime<Utc>>
}
pub type MyOrganizationJoinRequests = Vec<MyOrganizationJoinRequest>;

// The query string of GET /me/join-requests?page=1.
// One-based page number; calculate_offset_pagination rejects anything below 1 with a "page" validation error.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FetchMyOrganizationJoinRequestsQuery {
    pub page: i32
}

// The response of GET /me/join-requests: one page of the caller's join requests plus offset pagination info.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FetchMyOrganizationJoinRequestsResponse {
    pub join_requests: MyOrganizationJoinRequests,
    pub total: i64,
    pub page_size: i64,
    pub next_page: Option<i32>
}

// One invitation sent to the caller's email, in GET /me/invitations: which organization and who invited them.
// Filled by query_as! in fetch_my_organization_invitations.rs. `id` is what accept and decline take.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MyOrganizationInvitation {
    pub id: Uuid,
    pub organization_id: Uuid,
    pub organization_name: String,
    pub inviter_name: String,
    pub created_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>
}
pub type MyOrganizationInvitations = Vec<MyOrganizationInvitation>;

// The query string of GET /me/invitations?page=1.
// One-based page number; calculate_offset_pagination rejects anything below 1 with a "page" validation error.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FetchMyOrganizationInvitationsQuery {
    pub page: i32
}

// The response of GET /me/invitations: one page of invitations the caller can accept, plus offset pagination info.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FetchMyOrganizationInvitationsResponse {
    pub invitations: MyOrganizationInvitations,
    pub total: i64,
    pub page_size: i64,
    pub next_page: Option<i32>
}

// One pending join request in GET /organizations/{organization_id}/join-requests: who asked and when.
// Filled by query_as! in fetch_organization_join_requests.rs, which matches the query's column aliases to the
// field names. `id` is what accept and decline take ({request_id} in their paths).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OrganizationJoinRequestListItem {
    pub id: Uuid,
    pub user_id: UserId,
    pub name: String,
    pub email: String,
    pub image: Option<String>,
    pub created_at: DateTime<Utc>
}
pub type OrganizationJoinRequestListItems = Vec<OrganizationJoinRequestListItem>;

// The query string of GET /organizations/{organization_id}/join-requests?page=1.
// One-based page number; calculate_offset_pagination rejects anything below 1 with a "page" validation error.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FetchOrganizationJoinRequestsQuery {
    pub page: i32
}

// The response of GET /organizations/{organization_id}/join-requests: one page of pending requests plus offset
// pagination info. `total` counts every pending request of the organization; `next_page` is null on the last page.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FetchOrganizationJoinRequestsResponse {
    pub join_requests: OrganizationJoinRequestListItems,
    pub total: i64,
    pub page_size: i64,
    pub next_page: Option<i32>
}

// The response of POST /me/invitations/{invitation_id}/accept: the organization the user just joined, so the frontend can open it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AcceptOrganizationInvitationResponse {
    pub organization_id: Uuid
}

// One open invitation in GET /organizations/{organization_id}/invitations: not accepted yet, still valid or expired.
// Filled by query_as! in fetch_organization_pending_invitations.rs, which matches the query's column aliases to the
// field names. `is_expired`: it can no longer be accepted; inviting the same email again renews it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OrganizationPendingInvitation {
    pub id: Uuid,
    pub email: String,
    pub invited_by: UserId,
    pub inviter_name: String,
    pub created_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    pub is_expired: bool
}
pub type OrganizationPendingInvitations = Vec<OrganizationPendingInvitation>;

// The query string of GET /organizations/{organization_id}/invitations?page=1.
// One-based page number; calculate_offset_pagination rejects anything below 1 with a "page" validation error.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FetchOrganizationPendingInvitationsQuery {
    pub page: i32
}

// The response of GET /organizations/{organization_id}/invitations: one page of open invitations plus offset
// pagination info. `total` counts every open invitation of the organization; `next_page` is null on the last page.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FetchOrganizationPendingInvitationsResponse {
    pub invitations: OrganizationPendingInvitations,
    pub total: i64,
    pub page_size: i64,
    pub next_page: Option<i32>
}
