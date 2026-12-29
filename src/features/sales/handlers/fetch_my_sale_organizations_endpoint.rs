use axum::{Extension, Json, extract::State};

use crate::{
    errors::AppResult,
    features::{
        auth::auth_types::AuthenticatedUser,
        organizations::organizations_config::SUBSCRIPTION_PAYMENTS_ENABLED,
        sales::{
            queries::fetch_my_sale_organizations::fetch_my_sale_organizations,
            sales_types::FetchMySaleOrganizationsResponse,
        },
    },
    state::AppState,
};

// GET /me/sale-organizations, logged-in users only (see sales_routes.rs).
// Everything the "Record a Sale" page can pick from, without paging: the caller's organizations (archived and locked ones left out),
// each with its currency, the caller's own teams in it and its custom fields. With one organization or one team in the list,
// the app fills it in by itself.
// Answers 200 with { "organizations": [{ "id", "name", "currency", "teams": [{ "id", "name" }],
// "fields": [{ "id", "name", "type", "isOptional" }] }] }.
// No query string, no rate limit (a read, like the other GET endpoints).
pub async fn fetch_my_sale_organizations_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
) -> AppResult<Json<FetchMySaleOrganizationsResponse>> {
    let organizations =
        fetch_my_sale_organizations(&state.db, &caller.user_id, SUBSCRIPTION_PAYMENTS_ENABLED).await?;

    Ok(Json(FetchMySaleOrganizationsResponse { organizations }))
}
