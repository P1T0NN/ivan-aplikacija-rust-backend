use std::collections::HashMap;

use chrono::{DateTime, NaiveDate, Utc};
use garde::Validate;
use serde::{Deserialize, Serialize};
use sqlx::types::Json;
use uuid::Uuid;

use crate::features::{organizations::organizations_types::OrganizationCurrency, user::user_types::UserId};

// The JSON body of POST /organizations/{organization_id}/sales:
// { "amount": 1250, "teamId": "...", "fields": { "<field id>": "Ana" } }.
// `amount`: a whole number in the smallest unit of the organization's currency, so 12.50 is sent as 1250.
// More than 0 and at most 100,000,000.00, the same as the database ("saleAmountRange").
// `team_id`: the team the sale counts for. Missing or null only if the caller is in no team of this organization;
// record_sale checks that against the database.
// `fields`: what was typed into the organization's custom fields, by field id. Missing means nothing was filled in.
// record_sale checks each answer against its field.
#[derive(Deserialize, Validate)]
#[serde(rename_all = "camelCase")]
pub struct RecordSaleRequest {
    #[garde(range(min = 1, max = 10_000_000_000))]
    pub amount: i64,
    #[garde(skip)]
    pub team_id: Option<Uuid>,
    #[serde(default)]
    #[garde(skip)]
    pub fields: HashMap<Uuid, String>,
}

// One team, on the "Record a Sale" page (a team the caller can pick) and in the team filter of a member's sales.
// Read from the JSON list that fetch_my_sale_organizations.rs builds in SQL
// (Deserialize), and sent to the client as JSON (Serialize).
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaleTeam {
    pub id: Uuid,
    pub name: String,
}

// What a custom field accepts. Maps to the Postgres enum "saleFieldType"; "number", "text" and "any" in JSON.
// - Number: only digits. - Text: no digits. - Any: everything.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[sqlx(type_name = "\"saleFieldType\"", rename_all = "lowercase")]
#[serde(rename_all = "lowercase")]
pub enum SaleFieldType {
    Number,
    Text,
    Any,
}

// One custom field an organization added to its "Record a Sale" page. `is_optional`: false means a sale can't be saved
// while it is blank. Filled by query_as! in get_sale_fields.rs, and read from the JSON list that
// fetch_my_sale_organizations.rs builds in SQL (Deserialize).
// `type` is a reserved word in Rust, so the field is `field_type` here and "type" in JSON.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaleField {
    pub id: Uuid,
    pub name: String,
    #[serde(rename = "type")]
    pub field_type: SaleFieldType,
    pub is_optional: bool,
}

// One answer saved with a sale: the field's name as it was then, and what the seller typed. Saved in "sale"."fields".
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaleFieldAnswer {
    pub name: String,
    pub value: String,
}

// The response of GET /organizations/{organization_id}/sale-fields, in the order the fields are shown.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FetchSaleFieldsResponse {
    pub fields: Vec<SaleField>,
}

// The JSON body of POST /organizations/{organization_id}/sale-fields:
// { "name": "Customer", "type": "text", "isOptional": true }.
// `chars` counts characters like Postgres char_length ("saleFieldNameLength" allows 1 to 40).
#[derive(Deserialize, Validate)]
#[serde(rename_all = "camelCase")]
pub struct CreateSaleFieldRequest {
    #[garde(length(chars, min = 1, max = 40))]
    pub name: String,
    #[serde(rename = "type")]
    #[garde(skip)]
    pub field_type: SaleFieldType,
    #[garde(skip)]
    pub is_optional: bool,
}

// The response of POST /organizations/{organization_id}/sale-fields: the new field's id.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateSaleFieldResponse {
    pub field_id: Uuid,
}

// The JSON body of PATCH /organizations/{organization_id}/sale-fields/{field_id}: the same values as when creating one,
// each optional. A missing one (or null) stays as it is.
#[derive(Deserialize, Validate)]
#[serde(rename_all = "camelCase")]
pub struct UpdateSaleFieldRequest {
    #[garde(length(chars, min = 1, max = 40))]
    pub name: Option<String>,
    #[serde(rename = "type")]
    #[garde(skip)]
    pub field_type: Option<SaleFieldType>,
    #[garde(skip)]
    pub is_optional: Option<bool>,
}

// The JSON body of PUT /organizations/{organization_id}/sale-fields/order: every custom field's id, the first one on top.
// reorder_sale_fields checks the list against the database.
#[derive(Deserialize, Validate)]
#[serde(rename_all = "camelCase")]
pub struct ReorderSaleFieldsRequest {
    #[garde(skip)]
    pub field_ids: Vec<Uuid>,
}

// One organization the caller can record a sale in, with the caller's own teams there (empty if they are in none),
// and the organization's custom fields in the order they are shown.
// Filled by query_as! in fetch_my_sale_organizations.rs. `Json` is sqlx's wrapper for reading a JSON column;
// it is sent to the client as the plain list.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaleOrganization {
    pub id: Uuid,
    pub name: String,
    pub currency: OrganizationCurrency,
    pub teams: Json<Vec<SaleTeam>>,
    pub fields: Json<Vec<SaleField>>,
}

// The response of GET /me/sale-organizations: everything the "Record a Sale" page can pick from, without paging.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FetchMySaleOrganizationsResponse {
    pub organizations: Vec<SaleOrganization>,
}

// One sale in a member's list of sales. Filled by query_as! in fetch_sales_for_member.rs, which matches the query's
// column aliases to the field names.
// `amount` is in the smallest unit of the organization's currency (1250 is 12.50).
// `team_id` and `team_name` are both null if the seller was in no team, or the team was deleted later.
// `fields`: the answers to the custom fields, as they were saved with the sale. Blank ones are not in the list.
// `can_delete`: false if the prize for the sale's month was already given out. Otherwise
// true if the caller may delete this sale: they recorded it, or they have delete_member_sales
// (the same rule as delete_sale).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemberSaleListItem {
    pub id: Uuid,
    pub amount: i64,
    pub team_id: Option<Uuid>,
    pub team_name: Option<String>,
    pub fields: Json<Vec<SaleFieldAnswer>>,
    pub created_at: DateTime<Utc>,
    pub can_delete: bool,
}

// The query string of GET /organizations/{organization_id}/members/{user_id}/sales
// ?page=1&from=2026-12-01T00:00:00Z&to=2027-01-01T00:00:00Z&teamId=...&sort=newest. Only `page` is required.
// `page`: one-based page number; calculate_offset_pagination rejects anything below 1 with a "page" validation error.
// The rest are explained on MemberSalesFilters. The app works out `from` and `to`, because it knows the user's time zone.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FetchSalesForMemberQuery {
    pub page: i32,
    pub from: Option<DateTime<Utc>>,
    pub to: Option<DateTime<Utc>>,
    pub previous_from: Option<DateTime<Utc>>,
    pub previous_to: Option<DateTime<Utc>>,
    pub team_id: Option<Uuid>,
    #[serde(default)]
    pub sort: SalesSort,
}

// Which of a member's sales fetch_sales_for_member reads, and in what order. The default is every sale, newest first.
// `from`: keeps sales recorded at this moment or later. `to`: keeps sales recorded BEFORE this moment, so all of December
// is from December 1st 00:00 to January 1st 00:00. `team_id`: keeps sales recorded for this team. None means no filter.
// `previous_from` and `previous_to`: an earlier period to compare with, both or neither. They work like `from` and `to`,
// but only for the previous totals: they never change which sales are listed. The app picks them, because it knows the
// user's time zone, and for "today" it compares with yesterday until the same time.
#[derive(Debug, Default)]
pub struct MemberSalesFilters {
    pub from: Option<DateTime<Utc>>,
    pub to: Option<DateTime<Utc>>,
    pub previous_from: Option<DateTime<Utc>>,
    pub previous_to: Option<DateTime<Utc>>,
    pub team_id: Option<Uuid>,
    pub sort: SalesSort,
}

// The order of a list of sales (a member's, a team's or an organization's), from `?sort=`. Values are snake_case strings:
// "newest" (the default), "oldest", "highest_amount", "lowest_amount". Sales with the same amount are newest first.
// An unknown value (for example "?sort=team") is rejected as an invalid query string.
#[derive(Debug, Default, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SalesSort {
    #[default]
    Newest,
    Oldest,
    HighestAmount,
    LowestAmount,
}

impl SalesSort {
    // The word sent to SQL; the queries' ORDER BY picks its column from it.
    pub fn as_sql_word(self) -> &'static str {
        match self {
            Self::Newest => "newest",
            Self::Oldest => "oldest",
            Self::HighestAmount => "highest_amount",
            Self::LowestAmount => "lowest_amount",
        }
    }
}

// A period with both ends: from this moment, until BEFORE that one. Made by check_previous_sales_period.
#[derive(Debug, Clone, Copy)]
pub struct SalesPeriod {
    pub from: DateTime<Utc>,
    pub to: DateTime<Utc>,
}

// How many sales there are and what they add up to, in the smallest unit of the currency.
// Filled by query_as! in get_previous_sales_totals.rs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SalesTotals {
    pub total: i64,
    pub total_amount: i64,
}

// What fetch_sales_for_member returns: one page of sales, and the values explained on FetchSalesForMemberResponse.
// The endpoint copies it there together with the pagination fields.
#[derive(Debug)]
pub struct MemberSalesPage {
    pub member_name: String,
    pub sales: Vec<MemberSaleListItem>,
    pub total: i64,
    pub total_amount: i64,
    pub previous_totals: Option<SalesTotals>,
    pub teams: Vec<SaleTeam>,
}

// The response of GET /organizations/{organization_id}/members/{user_id}/sales: one page of the member's sales plus
// offset pagination info. `next_page` is null on the last page.
// `total` counts every sale that matches the filters, and `total_amount` adds them up (in the smallest unit of the
// currency). Both cover all pages, not just this one.
// `previous_total` and `previous_total_amount`: the same two for the earlier period to compare with. Both are null if none
// was sent, and both 0 if it has no sales.
// `teams`: every team this member has sales for, whatever the filters are, for the app's team filter.
// `member_name`: the member's current name, for the page's title. Always there, also when no sales match the filters.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FetchSalesForMemberResponse {
    pub member_name: String,
    pub sales: Vec<MemberSaleListItem>,
    pub total: i64,
    pub total_amount: i64,
    pub previous_total: Option<i64>,
    pub previous_total_amount: Option<i64>,
    pub teams: Vec<SaleTeam>,
    pub page_size: i64,
    pub next_page: Option<i32>,
}

// One sale in a team's list of sales. Filled by query_as! in fetch_sales_for_team.rs, which matches the query's
// column aliases to the field names.
// `amount` is in the smallest unit of the organization's currency (1250 is 12.50).
// `seller_id` and `seller_image` are null if the seller deleted their account; `seller_name` is always there.
// `fields`: the answers to the custom fields, as they were saved with the sale. Blank ones are not in the list.
// `can_delete` works like in MemberSaleListItem.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamSaleListItem {
    pub id: Uuid,
    pub amount: i64,
    pub seller_id: Option<UserId>,
    pub seller_name: String,
    pub seller_image: Option<String>,
    pub fields: Json<Vec<SaleFieldAnswer>>,
    pub created_at: DateTime<Utc>,
    pub can_delete: bool,
}

// The query string of GET /organizations/{organization_id}/teams/{team_id}/sales
// ?page=1&from=2026-12-01T00:00:00Z&to=2027-01-01T00:00:00Z&sort=newest. Only `page` is required.
// The same as FetchSalesForMemberQuery, without `teamId`: the team is in the path.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FetchSalesForTeamQuery {
    pub page: i32,
    pub from: Option<DateTime<Utc>>,
    pub to: Option<DateTime<Utc>>,
    pub previous_from: Option<DateTime<Utc>>,
    pub previous_to: Option<DateTime<Utc>>,
    #[serde(default)]
    pub sort: SalesSort,
}

// Which of a team's sales fetch_sales_for_team reads, and in what order. The default is every sale, newest first.
// All of them work like in MemberSalesFilters.
#[derive(Debug, Default)]
pub struct TeamSalesFilters {
    pub from: Option<DateTime<Utc>>,
    pub to: Option<DateTime<Utc>>,
    pub previous_from: Option<DateTime<Utc>>,
    pub previous_to: Option<DateTime<Utc>>,
    pub sort: SalesSort,
}

// What fetch_sales_for_team returns: one page of sales, and the values explained on FetchSalesForTeamResponse.
// The endpoint copies it there together with the pagination fields.
#[derive(Debug)]
pub struct TeamSalesPage {
    pub team_name: String,
    pub sales: Vec<TeamSaleListItem>,
    pub total: i64,
    pub total_amount: i64,
    pub previous_totals: Option<SalesTotals>,
}

// The response of GET /organizations/{organization_id}/teams/{team_id}/sales: one page of the team's sales plus
// offset pagination info. `next_page` is null on the last page.
// `total` counts every sale that matches the filters, and `total_amount` adds them up (in the smallest unit of the
// currency). Both cover all pages, not just this one.
// `previous_total` and `previous_total_amount`: the same two for the earlier period to compare with. Both are null if none
// was sent, and both 0 if it has no sales.
// `team_name`: the team's current name, for the page's title. Always there, also when no sales match the filters.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FetchSalesForTeamResponse {
    pub team_name: String,
    pub sales: Vec<TeamSaleListItem>,
    pub total: i64,
    pub total_amount: i64,
    pub previous_total: Option<i64>,
    pub previous_total_amount: Option<i64>,
    pub page_size: i64,
    pub next_page: Option<i32>,
}

// One sale in an organization's list of sales. Filled by query_as! in fetch_sales_for_organization.rs, which matches the
// query's column aliases to the field names. The seller works like in TeamSaleListItem, the team like in
// MemberSaleListItem, and `amount`, `fields` and `can_delete` like in both.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OrganizationSaleListItem {
    pub id: Uuid,
    pub amount: i64,
    pub seller_id: Option<UserId>,
    pub seller_name: String,
    pub seller_image: Option<String>,
    pub team_id: Option<Uuid>,
    pub team_name: Option<String>,
    pub fields: Json<Vec<SaleFieldAnswer>>,
    pub created_at: DateTime<Utc>,
    pub can_delete: bool,
}

// The query string of GET /organizations/{organization_id}/sales
// ?page=1&from=2026-12-01T00:00:00Z&to=2027-01-01T00:00:00Z&teamId=...&sort=newest. Only `page` is required.
// The same as FetchSalesForMemberQuery.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FetchSalesForOrganizationQuery {
    pub page: i32,
    pub from: Option<DateTime<Utc>>,
    pub to: Option<DateTime<Utc>>,
    pub previous_from: Option<DateTime<Utc>>,
    pub previous_to: Option<DateTime<Utc>>,
    pub team_id: Option<Uuid>,
    #[serde(default)]
    pub sort: SalesSort,
}

// Which of an organization's sales fetch_sales_for_organization reads, and in what order. The default is every sale,
// newest first. All of them work like in MemberSalesFilters.
#[derive(Debug, Default)]
pub struct OrganizationSalesFilters {
    pub from: Option<DateTime<Utc>>,
    pub to: Option<DateTime<Utc>>,
    pub previous_from: Option<DateTime<Utc>>,
    pub previous_to: Option<DateTime<Utc>>,
    pub team_id: Option<Uuid>,
    pub sort: SalesSort,
}

// What fetch_sales_for_organization returns: one page of sales, and the values explained on
// FetchSalesForOrganizationResponse. The endpoint copies it there together with the pagination fields.
#[derive(Debug)]
pub struct OrganizationSalesPage {
    pub organization_name: String,
    pub sales: Vec<OrganizationSaleListItem>,
    pub total: i64,
    pub total_amount: i64,
    pub previous_totals: Option<SalesTotals>,
    pub teams: Vec<SaleTeam>,
}

// The response of GET /organizations/{organization_id}/sales: one page of the organization's sales plus offset
// pagination info. `next_page` is null on the last page.
// `total` counts every sale that matches the filters, and `total_amount` adds them up (in the smallest unit of the
// currency). Both cover all pages, not just this one.
// `previous_total` and `previous_total_amount`: the same two for the earlier period to compare with. Both are null if none
// was sent, and both 0 if it has no sales.
// `teams`: every team that has sales, whatever the filters are, for the app's team filter.
// `organization_name`: the current name, for the page's title. Always there, also when no sales match the filters.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FetchSalesForOrganizationResponse {
    pub organization_name: String,
    pub sales: Vec<OrganizationSaleListItem>,
    pub total: i64,
    pub total_amount: i64,
    pub previous_total: Option<i64>,
    pub previous_total_amount: Option<i64>,
    pub teams: Vec<SaleTeam>,
    pub page_size: i64,
    pub next_page: Option<i32>,
}

// The query string of GET /organizations/{organization_id}/sales/daily-totals, and what fetch_daily_sales_totals reads
// by: ?from=2026-11-25T23:00:00Z&to=2026-12-25T23:00:00Z&timeZone=Europe/Belgrade&userId=...
// Only `userId` is optional. `from` and `to` work like in MemberSalesFilters.
// `time_zone`: the name of the phone's time zone, because a day starts at midnight for the user, not in UTC.
// fetch_daily_sales_totals checks that it exists.
// `user_id`: adds up only this member's sales. None means everyone's in the organization.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DailySalesTotalsFilters {
    pub from: DateTime<Utc>,
    pub to: DateTime<Utc>,
    pub time_zone: String,
    pub user_id: Option<UserId>,
}

// What was sold on one day. Filled by query_as! in fetch_daily_sales_totals.rs.
// `day`: the date in the requested time zone, "2026-12-24" in JSON. `total`: how many sales.
// `total_amount`: what they add up to, in the smallest unit of the organization's currency (1250 is 12.50).
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DailySalesTotal {
    pub day: NaiveDate,
    pub total: i64,
    pub total_amount: i64,
}

// The response of GET /organizations/{organization_id}/sales/daily-totals: only the days that have sales, oldest first.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FetchDailySalesTotalsResponse {
    pub days: Vec<DailySalesTotal>,
}
