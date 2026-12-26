use axum::{Extension, extract::State, http::StatusCode};
use uuid::Uuid;

use crate::{
    errors::AppResult,
    features::{
        auth::auth_types::AuthenticatedUser,
        ratelimit::{mutations::consume_ratelimit::consume_ratelimit, ratelimit_config::REORDER_SALE_FIELDS},
        sales::{mutations::reorder_sale_fields::reorder_sale_fields, sales_types::ReorderSaleFieldsRequest},
        validation::validation_types::{AppPath, ValidatedJson},
    },
    state::AppState,
};

// PUT /organizations/{organization_id}/sale-fields/order, logged-in users only (see sales_routes.rs).
// Body: { "fieldIds": ["...", "..."] }, every custom field of the organization, the first one on top.
// The rules live in the reorder_sale_fields mutation. Answers 204 No Content.
// 404 "organization" if the caller is not a member of it, 403 without edit_organization,
// 409 if the list is not exactly the organization's fields (someone added or deleted one in the meantime).
// ValidatedJson must be the last argument: it reads the request body, and axum allows only one body reader, last.
pub async fn reorder_sale_fields_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    AppPath(organization_id): AppPath<Uuid>,
    ValidatedJson(payload): ValidatedJson<ReorderSaleFieldsRequest>,
) -> AppResult<StatusCode> {
    if let Err(error) = consume_ratelimit(&state, Some(&caller.user_id), REORDER_SALE_FIELDS).await {
        return Err(error.into());
    }

    reorder_sale_fields(&state.db, &caller.user_id, organization_id, &payload.field_ids).await?;

    Ok(StatusCode::NO_CONTENT)
}
