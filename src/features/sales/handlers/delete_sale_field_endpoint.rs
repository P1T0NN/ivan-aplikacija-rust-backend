use axum::{Extension, extract::State, http::StatusCode};
use uuid::Uuid;

use crate::{
    errors::AppResult,
    features::{
        auth::auth_types::AuthenticatedUser,
        ratelimit::{mutations::consume_ratelimit::consume_ratelimit, ratelimit_config::DELETE_SALE_FIELD},
        sales::mutations::delete_sale_field::delete_sale_field,
        validation::validation_types::AppPath,
    },
    state::AppState,
};

// DELETE /organizations/{organization_id}/sale-fields/{field_id}, logged-in users only (see sales_routes.rs).
// Deletes a custom field; recorded sales keep their answers to it. The rules live in the delete_sale_field mutation.
// Answers 204 No Content. 404 "organization" if the caller is not a member of it, 403 without edit_organization,
// 404 "sale field" if the field is not one of this organization's. No body.
pub async fn delete_sale_field_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    AppPath((organization_id, field_id)): AppPath<(Uuid, Uuid)>,
) -> AppResult<StatusCode> {
    if let Err(error) = consume_ratelimit(&state, Some(&caller.user_id), DELETE_SALE_FIELD).await {
        return Err(error.into());
    }

    delete_sale_field(&state.db, state.background_queue.clone(), &caller.user_id, organization_id, field_id).await?;

    Ok(StatusCode::NO_CONTENT)
}
