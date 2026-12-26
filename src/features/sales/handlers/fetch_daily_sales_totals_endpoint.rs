use axum::{Extension, Json, extract::State};
use uuid::Uuid;

use crate::{
    errors::AppResult,
    features::{
        auth::auth_types::AuthenticatedUser,
        sales::{
            queries::fetch_daily_sales_totals::fetch_daily_sales_totals,
            sales_types::{DailySalesTotalsFilters, FetchDailySalesTotalsResponse},
        },
        validation::validation_types::{AppPath, AppQuery},
    },
    state::AppState,
};

// GET /organizations/{organization_id}/sales/daily-totals, logged-in users only (see sales_routes.rs).
// ?from=2026-11-25T23:00:00Z&to=2026-12-25T23:00:00Z&timeZone=Europe/Belgrade&userId=...
// How much was sold on each day of a period, for a chart. `from`, `to` and `timeZone` are required.
// Without `userId`: the whole organization's sales. With it: only that member's.
// Everyone may read their own; the rest needs the view_member_sales permission (the owner always has it).
// Answers 200 with { "days": [{ "day": "2026-12-24", "total", "totalAmount" }] }: only days that have sales, oldest
// first, and an empty list if there are none. No paging: a period has at most 366 days.
// 400 if a required value is missing or a date is malformed,
// 404 "organization" if the caller is not a member of it, 403 if they lack the permission,
// 404 "member" if that user is not a member of this organization,
// 422 with a "to" field error if `to` is not after `from`, or they are more than 366 days apart,
// 422 with a "timeZone" field error if there is no time zone with that name.
// No body, no rate limit (a read, like the other GET endpoints).
pub async fn fetch_daily_sales_totals_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    AppPath(organization_id): AppPath<Uuid>,
    AppQuery(filters): AppQuery<DailySalesTotalsFilters>,
) -> AppResult<Json<FetchDailySalesTotalsResponse>> {
    let days = fetch_daily_sales_totals(&state.db, &caller.user_id, organization_id, &filters).await?;

    Ok(Json(FetchDailySalesTotalsResponse { days }))
}
