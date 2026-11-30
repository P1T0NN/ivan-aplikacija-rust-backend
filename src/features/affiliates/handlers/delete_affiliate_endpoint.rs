use axum::{Extension, Json, extract::State};

use crate::{
    errors::AppResult, features::{
        affiliates::{affiliates_result_codes::AFFILIATE_DELETED_SUCCESSFULLY, affiliates_types::DeleteAffiliateRequest, mutations::delete_affiliate::delete_affiliate}, auth::auth_types::AuthenticatedUser, ratelimit::{
            mutations::consume_ratelimit::consume_ratelimit, 
            ratelimit_config::DELETE_AFFILIATE
        }
    }, state::AppState
};

pub async fn delete_affiliate_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    Json(payload): Json<DeleteAffiliateRequest>
) -> AppResult<&'static str> {
    if let Err(error) = consume_ratelimit(&state, Some(caller.user_id), DELETE_AFFILIATE).await {
        return Err(error.into());
    }

    if let Err(error) = delete_affiliate(&state, payload.user_id).await {
        return Err(error.into());
    }

    Ok(AFFILIATE_DELETED_SUCCESSFULLY)
}
