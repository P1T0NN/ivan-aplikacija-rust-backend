use axum::{Extension, Json, extract::State};
use uuid::Uuid;

use crate::{
    errors::AppResult,
    features::{
        auth::auth_types::AuthenticatedUser,
        sales::{queries::fetch_sale_fields::fetch_sale_fields, sales_types::FetchSaleFieldsResponse},
        validation::validation_types::AppPath,
    },
    state::AppState,
};

// GET /organizations/{organization_id}/sale-fields, logged-in users only (see sales_routes.rs).
// Every custom field of the organization in the order they are shown, without paging (there are at most 10).
// For the "Manage sale fields" page. The amount and the team are part of every sale, so they are not in this list.
// Answers 200 with { "fields": [{ "id", "name", "type", "isOptional" }] }.
// 404 "organization" if the caller is not a member of it, 403 without edit_organization.
// No query string, no rate limit (a read, like the other GET endpoints).
pub async fn fetch_sale_fields_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    AppPath(organization_id): AppPath<Uuid>,
) -> AppResult<Json<FetchSaleFieldsResponse>> {
    let fields = fetch_sale_fields(&state.db, &caller.user_id, organization_id).await?;

    Ok(Json(FetchSaleFieldsResponse { fields }))
}
