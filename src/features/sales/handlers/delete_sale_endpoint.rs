use axum::{Extension, extract::State, http::StatusCode};
use uuid::Uuid;

use crate::{
    errors::AppResult,
    features::{
        auth::auth_types::AuthenticatedUser,
        ratelimit::{mutations::consume_ratelimit::consume_ratelimit, ratelimit_config::DELETE_SALE},
        sales::mutations::delete_sale::delete_sale,
        validation::validation_types::AppPath,
    },
    state::AppState,
};

// DELETE /organizations/{organization_id}/sales/{sale_id}, logged-in users only (see sales_routes.rs).
// Deletes a sale for good; the rules live in the delete_sale mutation. Answers 204 No Content.
// Everyone may delete their own; another member's needs the delete_member_sales permission (the owner always has it).
// 404 "organization" if the caller is not a member of it, 404 "sale" if the sale is not one of this organization's,
// 403 if someone else recorded it and the caller lacks the permission,
// 409 if the leaderboard prize for the sale's month was already given out. No body.
pub async fn delete_sale_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    AppPath((organization_id, sale_id)): AppPath<(Uuid, Uuid)>,
) -> AppResult<StatusCode> {
    if let Err(error) = consume_ratelimit(&state, Some(&caller.user_id), DELETE_SALE).await {
        return Err(error.into());
    }

    delete_sale(&state.db, state.background_queue.clone(), &caller.user_id, organization_id, sale_id).await?;

    Ok(StatusCode::NO_CONTENT)
}
