use axum::{Extension, Json, extract::State};

use crate::{
    errors::AppResult, features::{
        affiliates::{
            affiliates_result_codes::AFFILIATE_CREATED_SUCCESSFULLY, affiliates_types::CreateAffiliateRequest, mutations::create_affiliate::create_affiliate,
        }, auth::auth_types::AuthenticatedUser, ratelimit::{
            mutations::consume_ratelimit::consume_ratelimit, ratelimit_config::CREATE_AFFILIATE,
        },
    }, state::AppState,
};

pub async fn create_affiliate_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    Json(payload): Json<CreateAffiliateRequest>
) -> AppResult<&'static str> {
    if let Err(error) = consume_ratelimit(&state, Some(caller.user_id), CREATE_AFFILIATE).await {
        return Err(error.into());
    }

    if let Err(error) = create_affiliate(&state.db, payload.user_id, payload.affiliate_code).await {
        return Err(error.into());
    }

    Ok(AFFILIATE_CREATED_SUCCESSFULLY)
}
