use crate::errors::AppError;

#[derive(Debug, thiserror::Error)]
pub enum StripeError {
    /// Stripe can't be reached, took too long, or answered with something we don't understand.
    #[error("could not reach Stripe: {0}")]
    Unreachable(#[from] reqwest::Error),
    /// Stripe answered with an error, for example a wrong key or a price that doesn't exist.
    #[error("Stripe answered with {status}: {message}")]
    Refused { status: u16, message: String },
    /// Stripe created a payment page without a link. Should never happen.
    #[error("Stripe did not return a link to the payment page")]
    MissingCheckoutUrl,
    /// A call to our webhook that Stripe didn't sign, or signed too long ago. If all of them fail, STRIPE_WEBHOOK_SECRET is
    /// wrong: every webhook endpoint in Stripe, and the Stripe CLI, has its own.
    #[error("invalid Stripe signature")]
    InvalidSignature,
    /// Stripe signed the event, but we can't read it. Should never happen.
    #[error("could not read the Stripe event: {0}")]
    UnreadableEvent(serde_json::Error),
}

impl From<StripeError> for AppError {
    fn from(error: StripeError) -> Self {
        match error {
            error @ StripeError::InvalidSignature => Self::BadRequest(error.to_string()),
            // Our setup or Stripe's side failed, not the caller's input: log it, answer with a generic 500.
            error @ (StripeError::Unreachable(_)
            | StripeError::Refused { .. }
            | StripeError::MissingCheckoutUrl
            | StripeError::UnreadableEvent(_)) => Self::internal(error),
        }
    }
}
