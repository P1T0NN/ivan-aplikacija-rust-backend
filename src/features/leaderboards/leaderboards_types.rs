use chrono::{DateTime, NaiveDate, Utc};
use garde::Validate;
use serde::{Deserialize, Serialize};
use sqlx::types::Json;
use uuid::Uuid;

use crate::features::{
    leaderboards::{
        leaderboards_config::{MAX_LEADERBOARD_PRIZE_LENGTH, UNSEEN_AWARDS_LIMIT},
        utils::validate_leaderboard_rewards::validate_leaderboard_rewards,
    },
    organizations::organizations_types::OrganizationCurrency,
    user::user_types::UserId,
};

// What a leaderboard ranks by. Maps to the Postgres enum "leaderboardMetric"; "money" and "sales" in JSON.
// - Money: what the sales of a member (or team) add up to. - Sales: how many sales they recorded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[sqlx(type_name = "\"leaderboardMetric\"", rename_all = "lowercase")]
#[serde(rename_all = "lowercase")]
pub enum LeaderboardMetric {
    Money,
    Sales,
}

// The prize for one finishing place, as plain text: { "place": 1, "prize": "100 EUR bonus" }.
// Saved as a JSON list in "leaderboard"."rewards", sent to the app, and read from the body of the PATCH below.
// `place` is checked together with the other prizes, by validate_leaderboard_rewards.
#[derive(Debug, Clone, Serialize, Deserialize, Validate)]
#[serde(rename_all = "camelCase")]
pub struct LeaderboardReward {
    #[garde(skip)]
    pub place: i32,
    #[garde(length(chars, min = 1, max = MAX_LEADERBOARD_PRIZE_LENGTH))]
    pub prize: String,
}

// The JSON body of PATCH /organizations/{organization_id}/teams/{team_id}/leaderboard and
// PATCH /organizations/{organization_id}/leaderboard: every field is optional.
// A missing field (or null) leaves that part as it is; "rewards": [] removes the prizes.
// `metric`: what it ranks by, and what its prize goes by.
// `rewards` replaces all the prizes. dive checks each prize, custom(validate_leaderboard_rewards) checks the places.
#[derive(Deserialize, Validate)]
#[serde(rename_all = "camelCase")]
pub struct UpdateLeaderboardRequest {
    #[garde(length(chars, min = 1, max = 50))]
    pub name: Option<String>,
    #[garde(skip)]
    pub metric: Option<LeaderboardMetric>,
    #[garde(dive, custom(validate_leaderboard_rewards))]
    pub rewards: Option<Vec<LeaderboardReward>>,
}

// The query string of GET /organizations/{organization_id}/teams/{team_id}/leaderboard and
// GET /organizations/{organization_id}/leaderboard: ?page=1&month=2026-12-01. Only `page` is required.
// `month`: any day of the month to show. Missing means this month, in the organization's time zone.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FetchLeaderboardQuery {
    pub page: i32,
    pub month: Option<NaiveDate>,
}

// A team's leaderboard and the month being shown. Filled by query_as! in get_team_leaderboard.rs.
// Months are sent as their first day, like "2026-12-01".
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamLeaderboard {
    pub id: Uuid,
    pub name: String,
    // What it ranks by, and what its prize goes by.
    pub metric: LeaderboardMetric,
    // Its prizes as they are now, so only right for the current month. Empty when it has none.
    pub rewards: Json<Vec<LeaderboardReward>>,
    // The organization's: amounts are in the smallest unit of `currency`, and months follow `time_zone`.
    pub currency: OrganizationCurrency,
    pub time_zone: String,
    pub month: NaiveDate,
    // The months that can be picked: from the one the team was created in to the current one.
    pub first_month: NaiveDate,
    pub current_month: NaiveDate,
    // The exact moments the shown month starts and ends. The end is sent too, for a "3 days left" text.
    #[serde(skip)]
    pub month_start: DateTime<Utc>,
    pub month_end: DateTime<Utc>,
    // The team's lead, to work out if the caller can edit the leaderboard.
    #[serde(skip)]
    pub lead_id: UserId,
    // How many people are in the team, so how many are ranked. Sent as `total` next to the pagination fields.
    #[serde(skip)]
    pub member_count: i64,
}

// One member's place on a leaderboard in one month. Filled by query_as! in get_leaderboard_standings.rs.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LeaderboardStanding {
    pub user_id: UserId,
    pub name: String,
    pub image: Option<String>,
    // Members with the same score share a rank, and the next one is skipped: 1, 1, 3.
    pub rank: i64,
    // The number they are ranked by, from the leaderboard's `metric`: what their sales add up to, in the smallest unit
    // of the currency (1250 is 12.50), or how many sales they recorded.
    pub score: i64,
    pub is_you: bool,
    // False only for the caller's own row, when it belongs to another page than the one that was asked for.
    #[serde(skip)]
    pub is_on_page: bool,
}

// Who won a prize in the shown month, on a team's or the organization's leaderboard.
// Filled by query_as! in get_leaderboard_winners.rs.
// `team_name`: the team that won, on the organization's leaderboard. The user is its lead then, who got the prize.
// Null on a team's leaderboard.
// The name, prize and score are from when it was won, so they can differ from the ranking next to them.
// `user_id`: null if the winner deleted their account since. `metric`: what the leaderboard ranked by then, and so what
// `score` is: money in the smallest unit of the currency, or a number of sales.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LeaderboardWinner {
    pub id: Uuid,
    pub user_id: Option<UserId>,
    pub name: String,
    pub image: Option<String>,
    pub team_name: Option<String>,
    pub place: i32,
    pub prize: String,
    pub metric: LeaderboardMetric,
    pub score: i64,
    pub is_you: bool,
}

// What fetch_team_leaderboard returns. Not sent as JSON itself: the endpoint copies it into
// FetchTeamLeaderboardResponse together with the pagination fields.
pub struct TeamLeaderboardPage {
    pub leaderboard: TeamLeaderboard,
    pub standings: Vec<LeaderboardStanding>,
    pub you: Option<LeaderboardStanding>,
    pub winners: Vec<LeaderboardWinner>,
    pub can_edit_leaderboard: bool,
}

// The response of GET /organizations/{organization_id}/teams/{team_id}/leaderboard.
// `standings`: one page of the team's members, best first.
// `you`: the caller's own place, whichever page is shown. Null if they are not in the team.
// `winners`: who won the prizes of the shown month. Empty for the current month, or if nobody won.
// `can_edit_leaderboard`: true if the caller is the team's lead or the organization's owner, so the app can show "Edit".
// `total`: how many members are ranked, on all pages.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FetchTeamLeaderboardResponse {
    pub leaderboard: TeamLeaderboard,
    pub standings: Vec<LeaderboardStanding>,
    pub you: Option<LeaderboardStanding>,
    pub winners: Vec<LeaderboardWinner>,
    pub can_edit_leaderboard: bool,
    pub total: i64,
    pub page_size: i64,
    pub next_page: Option<i32>,
}

// An organization's leaderboard, which ranks its teams, and the month being shown.
// Filled by query_as! in get_organization_leaderboard.rs. Months are sent as their first day, like "2026-12-01".
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OrganizationLeaderboard {
    pub id: Uuid,
    pub name: String,
    // What it ranks by, and what its prize goes by.
    pub metric: LeaderboardMetric,
    // Its prizes as they are now, so only right for the current month. Empty when it has none.
    pub rewards: Json<Vec<LeaderboardReward>>,
    // The organization's: amounts are in the smallest unit of `currency`, and months follow `time_zone`.
    pub currency: OrganizationCurrency,
    pub time_zone: String,
    pub month: NaiveDate,
    // The months that can be picked: from the one the organization was created in to the current one.
    pub first_month: NaiveDate,
    pub current_month: NaiveDate,
    // The exact moments the shown month starts and ends. The end is sent too, for a "3 days left" text.
    #[serde(skip)]
    pub month_start: DateTime<Utc>,
    pub month_end: DateTime<Utc>,
    // How many teams the organization has, so how many are ranked. Sent as `total` next to the pagination fields.
    #[serde(skip)]
    pub team_count: i64,
}

// One team's place on the organization's leaderboard in one month. Filled by query_as! in get_team_standings.rs.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamStanding {
    pub team_id: Uuid,
    pub name: String,
    // Teams with the same score share a rank, and the next one is skipped: 1, 1, 3.
    pub rank: i64,
    // The number they are ranked by, from the leaderboard's `metric`: what the team's sales add up to, in the smallest
    // unit of the currency (1250 is 12.50), or how many sales were recorded for it.
    pub score: i64,
    // True if the caller is in this team.
    pub is_your_team: bool,
    // True if the caller may see this team, so the app can open its page: they are in it, or they have the
    // view_all_teams permission (the owner always has it). The same rule as require_team_visible.
    pub can_open: bool,
    // False only for the caller's own teams, when they belong to another page than the one that was asked for.
    #[serde(skip)]
    pub is_on_page: bool,
}

// What fetch_organization_leaderboard returns. Not sent as JSON itself: the endpoint copies it into
// FetchOrganizationLeaderboardResponse together with the pagination fields.
pub struct OrganizationLeaderboardPage {
    pub leaderboard: OrganizationLeaderboard,
    pub standings: Vec<TeamStanding>,
    pub your_teams: Vec<TeamStanding>,
    pub winners: Vec<LeaderboardWinner>,
    pub can_edit_leaderboard: bool,
}

// The response of GET /organizations/{organization_id}/leaderboard.
// `standings`: one page of the organization's teams, best first.
// `your_teams`: the places of the teams the caller is in, whichever page is shown. Empty if they are in none.
// `winners`: who won the prizes of the shown month. Empty for the current month, or if nobody won.
// `can_edit_leaderboard`: true if the caller is the organization's owner, so the app can show "Edit".
// `total`: how many teams are ranked, on all pages.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FetchOrganizationLeaderboardResponse {
    pub leaderboard: OrganizationLeaderboard,
    pub standings: Vec<TeamStanding>,
    pub your_teams: Vec<TeamStanding>,
    pub winners: Vec<LeaderboardWinner>,
    pub can_edit_leaderboard: bool,
    pub total: i64,
    pub page_size: i64,
    pub next_page: Option<i32>,
}

// One prize the caller won and hasn't seen yet, in GET /me/leaderboard-awards/unseen.
// Filled by query_as! in fetch_my_unseen_awards.rs. The leaderboard's name, the prize and the score are from when it was won.
// `team_name`: set if a team the caller led won it on the organization's leaderboard. Null if they won it themselves.
// `month`: the month it was won in, as its first day.
// `score`: money in the smallest unit of `currency`, or a number of sales, depending on `metric`.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnseenAward {
    pub id: Uuid,
    pub organization_name: String,
    pub leaderboard_name: String,
    pub team_name: Option<String>,
    pub month: NaiveDate,
    pub place: i32,
    pub prize: String,
    pub metric: LeaderboardMetric,
    pub score: i64,
    pub currency: OrganizationCurrency,
}

// The response of GET /me/leaderboard-awards/unseen: at most UNSEEN_AWARDS_LIMIT prizes, oldest first.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FetchMyUnseenAwardsResponse {
    pub awards: Vec<UnseenAward>,
}

// The JSON body of POST /me/leaderboard-awards/seen: { "awardIds": ["..."] }, 1 to UNSEEN_AWARDS_LIMIT ids.
#[derive(Deserialize, Validate)]
#[serde(rename_all = "camelCase")]
pub struct MarkMyAwardsSeenRequest {
    #[garde(length(min = 1, max = UNSEEN_AWARDS_LIMIT as usize))]
    pub award_ids: Vec<Uuid>,
}
