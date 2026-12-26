use axum::{
    Router, middleware,
    routing::{delete, get, patch, put},
};

use crate::{
    features::{
        auth::auth_middleware::require_authenticated,
        sales::handlers::{
            create_sale_field_endpoint::create_sale_field_endpoint,
            delete_sale_endpoint::delete_sale_endpoint,
            delete_sale_field_endpoint::delete_sale_field_endpoint,
            fetch_daily_sales_totals_endpoint::fetch_daily_sales_totals_endpoint,
            fetch_my_sale_organizations_endpoint::fetch_my_sale_organizations_endpoint,
            fetch_sale_fields_endpoint::fetch_sale_fields_endpoint,
            fetch_sales_for_member_endpoint::fetch_sales_for_member_endpoint,
            fetch_sales_for_organization_endpoint::fetch_sales_for_organization_endpoint,
            fetch_sales_for_team_endpoint::fetch_sales_for_team_endpoint,
            record_sale_endpoint::record_sale_endpoint,
            reorder_sale_fields_endpoint::reorder_sale_fields_endpoint,
            update_sale_field_endpoint::update_sale_field_endpoint,
        },
    },
    state::AppState,
};

// Sales routes. Any logged-in user may call them (no admin check):
// require_authenticated rejects anonymous callers with 401 and gives handlers the caller as Extension<AuthenticatedUser>.
pub fn sales_routes(state: &AppState) -> Router<AppState> {
    Router::new()
        // The organizations and teams the "Record a Sale" page can pick from.
        .route("/me/sale-organizations", get(fetch_my_sale_organizations_endpoint))
        // {organization_id} is read by the handlers' AppPath<Uuid>. GET lists every sale of the organization (?page=1),
        // POST records one (the amount, the team and the custom fields come in the JSON body).
        .route(
            "/organizations/{organization_id}/sales",
            get(fetch_sales_for_organization_endpoint).post(record_sale_endpoint),
        )
        // What was sold on each day (?from=...&to=...&timeZone=...). axum prefers this fixed path over {sale_id} below.
        .route("/organizations/{organization_id}/sales/daily-totals", get(fetch_daily_sales_totals_endpoint))
        // Deletes one sale. Both path parts are read by the handler's AppPath<(Uuid, Uuid)>.
        .route("/organizations/{organization_id}/sales/{sale_id}", delete(delete_sale_endpoint))
        // One member's sales (?page=1). Both path parts are read by the handler's AppPath<(Uuid, UserId)>.
        .route("/organizations/{organization_id}/members/{user_id}/sales", get(fetch_sales_for_member_endpoint))
        // One team's sales (?page=1). Both path parts are read by the handler's AppPath<(Uuid, Uuid)>.
        .route("/organizations/{organization_id}/teams/{team_id}/sales", get(fetch_sales_for_team_endpoint))
        // The custom fields of the "Record a Sale" page: GET lists them, POST adds one (JSON body).
        .route(
            "/organizations/{organization_id}/sale-fields",
            get(fetch_sale_fields_endpoint).post(create_sale_field_endpoint),
        )
        // PUT saves a new order (every field's id in the JSON body). axum prefers this fixed path over {field_id} below.
        .route("/organizations/{organization_id}/sale-fields/order", put(reorder_sale_fields_endpoint))
        // PATCH changes one field (JSON body), DELETE deletes it.
        .route(
            "/organizations/{organization_id}/sale-fields/{field_id}",
            patch(update_sale_field_endpoint).delete(delete_sale_field_endpoint),
        )
        .route_layer(middleware::from_fn_with_state(state.clone(), require_authenticated))
}
