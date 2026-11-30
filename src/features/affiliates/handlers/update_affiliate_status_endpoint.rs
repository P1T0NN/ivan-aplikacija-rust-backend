use axum::{Extension, Json, extract::State};

use crate::{errors::AppResult, features::{affiliates::{affiliates_result_codes::AFFILIATE_STATUS_UPDATED_SUCCESSFULLY, affiliates_types::UpdateAffiliateStatusRequest, mutations::update_affiliate_status::update_affiliate_status}, auth::auth_types::AuthenticatedUser, ratelimit::{mutations::consume_ratelimit::consume_ratelimit, ratelimit_config::UPDATE_AFFILIATE_STATUS}}, state::AppState};

pub async fn update_affiliate_status_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    Json(payload): Json<UpdateAffiliateStatusRequest>
) -> AppResult<&'static str> {
    if let Err(error) = consume_ratelimit(&state, Some(caller.user_id), UPDATE_AFFILIATE_STATUS).await {
        return Err(error.into());
    }

    if let Err(error) = update_affiliate_status(&state, payload.user_id, payload.new_status).await {
        return Err(error.into());
    }

    Ok(AFFILIATE_STATUS_UPDATED_SUCCESSFULLY)
}
