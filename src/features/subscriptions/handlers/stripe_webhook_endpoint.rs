use axum::{
    body::Bytes,
    extract::State,
    http::{HeaderMap, StatusCode},
};

use crate::{
    errors::{AppError, AppResult},
    features::subscriptions::mutations::handle_stripe_event::handle_stripe_event,
    state::AppState,
};

// POST /webhooks/stripe, called only by Stripe, never by the website or the app. No login: the "Stripe-Signature" header
// proves that it is Stripe.
// `body` is Bytes and not ValidatedJson, because the signature only fits the exact bytes Stripe sent.
// No consume_ratelimit: Stripe sends many events at once from a few addresses, and a refused one would arrive late.
// Calls with a wrong signature are refused before anything reads the database.
// Answers 202 when the event is accepted, also if there was nothing to do. The work runs afterwards, as a job.
// 400 if the signature is missing or wrong, 503 if a Stripe variable is missing in .env, 500 if the job can't be saved.
// Stripe sends the event again later after every answer that is not 2xx.
pub async fn stripe_webhook_endpoint(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> AppResult<StatusCode> {
    let signature_header = match headers.get("stripe-signature").map(|value| value.to_str()) {
        Some(Ok(signature_header)) => signature_header,
        Some(Err(_)) | None => return Err(AppError::BadRequest("missing Stripe-Signature header".to_string())),
    };

    handle_stripe_event(&state.db, &state.jobs, state.stripe.as_ref(), signature_header, &body).await?;

    Ok(StatusCode::ACCEPTED)
}
