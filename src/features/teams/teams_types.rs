use chrono::{DateTime, Utc};
use garde::Validate;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::features::user::user_types::UserId;

// The JSON body of POST /organizations/{organization_id}/teams: { "name": "Sales", "description": "..." }.
// `description` is optional; missing, null or blank means no description. At most 100 characters.
// `chars` counts characters like Postgres char_length (the database allows 1 to 50: "teamNameLength").
#[derive(Deserialize, Validate)]
#[serde(rename_all = "camelCase")]
pub struct CreateTeamRequest {
    #[garde(length(chars, min = 1, max = 50))]
    pub name: String,
    #[garde(length(chars, max = 100))]
    pub description: Option<String>,
}

// The response of POST /organizations/{organization_id}/teams: the new team's id, so the frontend can open it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateTeamResponse {
    pub team_id: Uuid,
}

// The JSON body of POST /organizations/{organization_id}/teams/{team_id}/transfer-lead:
// { "userId": "..." }, the team member who becomes the lead.
// No garde rules: any text is a possible user id, and whether it is a team member is checked against the database.
#[derive(Deserialize, Validate)]
#[serde(rename_all = "camelCase")]
pub struct TransferTeamLeadRequest {
    #[garde(skip)]
    pub user_id: UserId,
}

// The JSON body of POST /organizations/{organization_id}/teams/{team_id}/members:
// { "userId": "..." }, the organization member to add to the team.
// No garde rules: any text is a possible user id, and whether it is a member is checked against the database.
#[derive(Deserialize, Validate)]
#[serde(rename_all = "camelCase")]
pub struct AddTeamMemberRequest {
    #[garde(skip)]
    pub user_id: UserId,
}

// One team in the organization's list of teams.
// Filled by query_as! in fetch_organization_teams.rs, which matches the query's column aliases to the field names.
// `description` is null when the team has none.
// `member_count` includes the lead. `is_member`: whether the caller is in the team. It is false only for callers who see
// every team (the owner, or a role with view_all_teams) and are not in this one.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamListItem {
    pub id: Uuid,
    pub name: String,
    pub description: Option<String>,
    pub created_at: DateTime<Utc>,
    pub lead_id: UserId,
    pub lead_name: String,
    pub lead_image: Option<String>,
    pub member_count: i64,
    pub is_member: bool,
}
pub type TeamListItems = Vec<TeamListItem>;

// The response of GET /organizations/{organization_id}/teams/{team_id}: the same fields as TeamListItem, plus
// `can_manage_team`: true if the caller is the team's lead or the organization's owner, so the app can show "Edit".
// view_all_teams does not make it true: it only allows viewing.
// `can_leave_team`: true if the caller is in the team and is not its lead. Being the owner makes no difference.
// With `is_member` the app can tell "you lead this team, pick a new lead first" (in the team, but can't leave) apart from
// "you're not in this team" (nothing to show).
// `can_view_sales`: true if the caller may open the team's sales: its lead, or anyone with view_member_sales
// (the owner always has it).
// Built in fetch_team.rs (all fields from its query except the `can_...` flags, which are worked out from them).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamDetails {
    pub id: Uuid,
    pub name: String,
    pub description: Option<String>,
    pub created_at: DateTime<Utc>,
    pub lead_id: UserId,
    pub lead_name: String,
    pub lead_image: Option<String>,
    pub member_count: i64,
    pub is_member: bool,
    pub can_manage_team: bool,
    pub can_leave_team: bool,
    pub can_view_sales: bool,
}

// The query string of GET /organizations/{organization_id}/teams?page=1.
// `page`: one-based page number; calculate_offset_pagination rejects anything below 1 with a "page" validation error.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FetchOrganizationTeamsQuery {
    pub page: i32,
}

// The response of GET /organizations/{organization_id}/teams: one page of teams plus offset pagination info.
// `total` counts every team the caller may see (all of them with view_all_teams, otherwise the ones they are in);
// `next_page` is null on the last page.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FetchOrganizationTeamsResponse {
    pub teams: TeamListItems,
    pub total: i64,
    pub page_size: i64,
    pub next_page: Option<i32>,
}

// The JSON body of PATCH /organizations/{organization_id}/teams/{team_id}: both fields are optional.
// { "name": "..." } renames, { "description": "..." } changes the description, both do both.
// A missing field (or null) leaves that part as it is; "description": "" removes the description.
// Same rules as creating a team ("teamNameLength", "teamDescriptionLength").
#[derive(Deserialize, Validate)]
#[serde(rename_all = "camelCase")]
pub struct UpdateTeamRequest {
    #[garde(length(chars, min = 1, max = 50))]
    pub name: Option<String>,
    #[garde(length(chars, max = 100))]
    pub description: Option<String>,
}

// One member in a team's list of members. No email: this list is open to everyone in the team and to view_all_teams,
// and seeing emails needs the view_members permission.
// Filled by query_as! in fetch_team_members.rs, which matches the query's column aliases to the field names.
// `joined_at`: when they joined the team, not the organization.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamMemberListItem {
    pub user_id: UserId,
    pub name: String,
    pub image: Option<String>,
    pub is_lead: bool,
    pub joined_at: DateTime<Utc>,
}
pub type TeamMemberListItems = Vec<TeamMemberListItem>;

// The query string of GET /organizations/{organization_id}/teams/{team_id}/members?page=1&search=og.
// `page`: one-based page number; calculate_offset_pagination rejects anything below 1 with a "page" validation error.
// `search`: optional. Keeps members whose name STARTS WITH it, ignoring upper/lowercase.
// Missing or only spaces means no filter. At most 100 characters.
#[derive(Deserialize, Validate)]
#[serde(rename_all = "camelCase")]
pub struct FetchTeamMembersQuery {
    #[garde(skip)]
    pub page: i32,
    #[garde(length(chars, max = 100))]
    pub search: Option<String>,
}

// The response of GET /organizations/{organization_id}/teams/{team_id}/members: one page of members plus offset
// pagination info. `total` counts every member matching the search; `next_page` is null on the last page.
// `can_manage_team`: true if the caller is the team's lead or the organization's owner, so the app can show "add", "remove" and
// "make lead". view_all_teams does not make it true: it only allows viewing. It is the same on every page and
// for every search.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FetchTeamMembersResponse {
    pub members: TeamMemberListItems,
    pub total: i64,
    pub page_size: i64,
    pub next_page: Option<i32>,
    pub can_manage_team: bool,
}

// What fetch_team_members returns: one page of members, the number of members matching the search (every page), and the flag
// above. The endpoint copies it into FetchTeamMembersResponse together with the pagination fields.
#[derive(Debug)]
pub struct TeamMembersPage {
    pub members: TeamMemberListItems,
    pub total: i64,
    pub can_manage_team: bool,
}

// One organization member who is not in the team yet, for picking who to add.
// No email: the team's lead may not have the view_members permission.
// Filled by query_as! in fetch_members_not_in_team.rs, which matches the query's column aliases to the field names.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemberNotInTeamListItem {
    pub user_id: UserId,
    pub name: String,
    pub image: Option<String>,
}
pub type MemberNotInTeamListItems = Vec<MemberNotInTeamListItem>;

// The query string of GET /organizations/{organization_id}/teams/{team_id}/members-not-in-team?page=1&search=og.
// `page`: one-based page number; calculate_offset_pagination rejects anything below 1 with a "page" validation error.
// `search`: optional. Keeps members whose name STARTS WITH it, ignoring upper/lowercase.
// Missing or only spaces means no filter. At most 100 characters.
#[derive(Deserialize, Validate)]
#[serde(rename_all = "camelCase")]
pub struct FetchMembersNotInTeamQuery {
    #[garde(skip)]
    pub page: i32,
    #[garde(length(chars, max = 100))]
    pub search: Option<String>,
}

// The response of GET /organizations/{organization_id}/teams/{team_id}/members-not-in-team: one page of members
// plus offset pagination info. `total` counts every member matching the search; `next_page` is null on the last page.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FetchMembersNotInTeamResponse {
    pub members: MemberNotInTeamListItems,
    pub total: i64,
    pub page_size: i64,
    pub next_page: Option<i32>,
}

// One team the caller leads, in GET /me/led-teams. Filled by query_as! in fetch_my_led_teams.rs.
// The organization's id opens the team's page, and its name tells apart teams with the same name.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LedTeam {
    pub id: Uuid,
    pub name: String,
    pub organization_id: Uuid,
    pub organization_name: String,
}

// The response of GET /me/led-teams: every team the caller leads in organizations that are not archived, without paging.
// Each one blocks deleting the account until it has a new lead.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FetchMyLedTeamsResponse {
    pub teams: Vec<LedTeam>,
}
