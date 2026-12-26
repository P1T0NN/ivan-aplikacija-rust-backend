use axum::{Extension, extract::State, http::StatusCode};
use uuid::Uuid;

use crate::{
    errors::AppResult,
    features::{
        auth::auth_types::AuthenticatedUser,
        ratelimit::{mutations::consume_ratelimit::consume_ratelimit, ratelimit_config::UPDATE_SALE_FIELD},
        sales::{mutations::update_sale_field::update_sale_field, sales_types::UpdateSaleFieldRequest},
        validation::validation_types::{AppPath, ValidatedJson},
    },
    state::AppState,
};

// PATCH /organizations/{organization_id}/sale-fields/{field_id}, logged-in users only (see sales_routes.rs).
// Body: { "name": "...", "type": "...", "isOptional": ... }, each one optional: a missing one stays as it is.
// The rules live in the update_sale_field mutation. Answers 204 No Content.
// 404 "organization" if the caller is not a member of it, 403 without edit_organization,
// 404 "sale field" if the field is not one of this organization's, 409 if the name is taken (ignoring case),
// 422 with a "name" field error if the name is not 1 to 40 characters, 400 if the type is not a known value.
// ValidatedJson must be the last argument: it reads the request body, and axum allows only one body reader, last.
pub async fn update_sale_field_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    AppPath((organization_id, field_id)): AppPath<(Uuid, Uuid)>,
    ValidatedJson(payload): ValidatedJson<UpdateSaleFieldRequest>,
) -> AppResult<StatusCode> {
    if let Err(error) = consume_ratelimit(&state, Some(&caller.user_id), UPDATE_SALE_FIELD).await {
        return Err(error.into());
    }

    update_sale_field(
        &state.db,
        &caller.user_id,
        organization_id,
        field_id,
        payload.name,
        payload.field_type,
        payload.is_optional,
    )
    .await?;

    Ok(StatusCode::NO_CONTENT)
}
