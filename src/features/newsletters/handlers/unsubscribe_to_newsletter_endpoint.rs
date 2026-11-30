use axum::{Extension, Json, extract::State};

use crate::{
    errors::AppResult, 
    features::{
        auth::auth_types::AuthenticatedUser, 
        newsletters::{
            mutations::unsubscribe_to_newsletter::unsubscribe_to_newsletter, 
            newsletters_result_codes::NEWSLETTER_UNSUBSCRIBED_SUCCESSFULLY, 
            newsletters_types::UnsubscribeToNewsletterRequest
        }, 
        ratelimit::{
            mutations::consume_ratelimit::consume_ratelimit, 
            ratelimit_config::UNSUBSCRIBE_TO_NEWSLETTER
        }
    }, 
    state::AppState
};

pub async fn unsubscribe_to_newsletter_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    Json(payload): Json<UnsubscribeToNewsletterRequest>
) -> AppResult<&'static str> {
    if let Err(error) = consume_ratelimit(&state, Some(caller.user_id), UNSUBSCRIBE_TO_NEWSLETTER).await {
        return Err(error.into());
    }

    if let Err(error) = unsubscribe_to_newsletter(&state, &payload.email).await {
        return Err(error.into());
    }

    Ok(NEWSLETTER_UNSUBSCRIBED_SUCCESSFULLY)
}
