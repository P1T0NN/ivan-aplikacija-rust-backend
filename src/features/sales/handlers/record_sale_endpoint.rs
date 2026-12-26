use axum::{Extension, extract::State, http::StatusCode};
use uuid::Uuid;

use crate::{
    errors::AppResult,
    features::{
        auth::auth_types::AuthenticatedUser,
        ratelimit::{mutations::consume_ratelimit::consume_ratelimit, ratelimit_config::RECORD_SALE},
        sales::{mutations::record_sale::record_sale, sales_types::RecordSaleRequest},
        validation::validation_types::{AppPath, ValidatedJson},
    },
    state::AppState,
};

// POST /organizations/{organization_id}/sales, logged-in users only (see sales_routes.rs).
// Body: { "amount": 1250, "teamId": "...", "fields": { "<field id>": "Ana" } }. The caller records a sale of their own; any member may.
// The rules live in the record_sale mutation. Answers 201 Created with an empty body.
// 404 "organization" if the caller is not a member of it,
// 422 with an "amount" field error if it is not more than 0 and at most 100,000,000.00 (in cents: 10000000000),
// 422 with a "teamId" field error if the caller is not in that team, or sent none although they are in at least one,
// 422 with a "fields.<field id>" field error for every custom field that is required but blank, or filled in wrong.
// ValidatedJson must be the last argument: it reads the request body, and axum allows only one body reader, last.
pub async fn record_sale_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    AppPath(organization_id): AppPath<Uuid>,
    ValidatedJson(payload): ValidatedJson<RecordSaleRequest>,
) -> AppResult<StatusCode> {
    if let Err(error) = consume_ratelimit(&state, Some(&caller.user_id), RECORD_SALE).await {
        return Err(error.into());
    }

    record_sale(&state.db, &caller.user_id, organization_id, payload.team_id, payload.amount, &payload.fields).await?;

    Ok(StatusCode::CREATED)
}
