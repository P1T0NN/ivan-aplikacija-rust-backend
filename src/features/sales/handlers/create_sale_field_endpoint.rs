use axum::{Extension, Json, extract::State, http::StatusCode};
use uuid::Uuid;

use crate::{
    errors::AppResult,
    features::{
        auth::auth_types::AuthenticatedUser,
        ratelimit::{mutations::consume_ratelimit::consume_ratelimit, ratelimit_config::CREATE_SALE_FIELD},
        sales::{
            mutations::create_sale_field::create_sale_field,
            sales_types::{CreateSaleFieldRequest, CreateSaleFieldResponse},
        },
        validation::validation_types::{AppPath, ValidatedJson},
    },
    state::AppState,
};

// POST /organizations/{organization_id}/sale-fields, logged-in users only (see sales_routes.rs).
// Body: { "name": "Customer", "type": "text", "isOptional": true }. Adds a custom field, as the last one.
// The rules live in the create_sale_field mutation. Answers 201 Created with { "fieldId": "..." }.
// 404 "organization" if the caller is not a member of it, 403 without edit_organization,
// 409 if the name is already taken in this organization (ignoring case) or it already has 10 fields,
// 422 with a "name" field error if the name is not 1 to 40 characters, 400 if the type is not a known value.
// ValidatedJson must be the last argument: it reads the request body, and axum allows only one body reader, last.
pub async fn create_sale_field_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    AppPath(organization_id): AppPath<Uuid>,
    ValidatedJson(payload): ValidatedJson<CreateSaleFieldRequest>,
) -> AppResult<(StatusCode, Json<CreateSaleFieldResponse>)> {
    if let Err(error) = consume_ratelimit(&state, Some(&caller.user_id), CREATE_SALE_FIELD).await {
        return Err(error.into());
    }

    let field_id = create_sale_field(
        &state.db,
        &caller.user_id,
        organization_id,
        payload.name,
        payload.field_type,
        payload.is_optional,
    )
    .await?;

    Ok((StatusCode::CREATED, Json(CreateSaleFieldResponse { field_id })))
}
