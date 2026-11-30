use axum::{Extension, Json, extract::State};

use crate::{errors::AppResult, features::{auth::auth_types::AuthenticatedUser, newsletters::{mutations::subscribe_to_newsletter::subscribe_to_newsletter, newsletters_result_codes::NEWSLETTER_SUBSCRIBED_SUCCESSFULLY, newsletters_types::SubscribeToNewsletterRequest}, ratelimit::{mutations::consume_ratelimit::consume_ratelimit, ratelimit_config::SUBSCRIBE_TO_NEWSLETTER}}, state::AppState};

pub async fn subscribe_to_newsletter_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    Json(payload): Json<SubscribeToNewsletterRequest>
) -> AppResult<&'static str> {
    if let Err(error) = consume_ratelimit(&state, Some(caller.user_id), SUBSCRIBE_TO_NEWSLETTER).await {
        return Err(error.into());
    }

    if let Err(error) = subscribe_to_newsletter(&state, payload.email).await {
        return Err(error.into());
    }

    Ok(NEWSLETTER_SUBSCRIBED_SUCCESSFULLY)
}
