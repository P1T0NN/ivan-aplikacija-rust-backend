use chrono::{DateTime, Utc};
use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;
use subtle::ConstantTimeEq;

use crate::features::stripe::{
    stripe_config::STRIPE_SIGNATURE_MAX_AGE_IN_SECONDS, stripe_errors::StripeError,
};

// Checks that a webhook really comes from Stripe. Anyone can call our webhook address, but only Stripe and we know the
// webhook secret, and without it nobody can make a signature that fits the body.
// `header` is the "Stripe-Signature" header, like "t=1798765432,v1=5257a8...,v0=6ffbb5...": t is when it was signed, v1 is
// the signature. There can be more than one v1 (while the secret is being replaced), and one that fits is enough.
// Everything else in the header must be ignored, says Stripe.
// `body` must be the exact bytes Stripe sent. Reading it as JSON and writing it again would change them.
// InvalidSignature if it doesn't fit, is too old, or the header makes no sense.
pub fn verify_stripe_signature(
    webhook_secret: &str,
    header: &str,
    body: &[u8],
    now: DateTime<Utc>,
) -> Result<(), StripeError> {
    // 1. Take the header apart.
    let mut timestamp = None;
    let mut signatures = Vec::new();

    for part in header.split(',') {
        let Some((name, value)) = part.trim().split_once('=') else {
            continue;
        };

        if name == "t" {
            timestamp = Some(value);
        } else if name == "v1" {
            signatures.push(value);
        }
    }

    let Some(timestamp) = timestamp else {
        return Err(StripeError::InvalidSignature);
    };

    // 2. It must be recent. Otherwise someone who got hold of an old webhook could send it again later.
    let Ok(signed_at) = timestamp.parse::<i64>() else {
        return Err(StripeError::InvalidSignature);
    };

    if now.timestamp().abs_diff(signed_at) > STRIPE_SIGNATURE_MAX_AGE_IN_SECONDS {
        return Err(StripeError::InvalidSignature);
    }

    // 3. Make the signature ourselves, from "{timestamp}.{body}" and the secret, written as hex like Stripe's.
    let Ok(mut mac) = Hmac::<Sha256>::new_from_slice(webhook_secret.as_bytes()) else {
        return Err(StripeError::InvalidSignature);
    };

    mac.update(timestamp.as_bytes());
    mac.update(b".");
    mac.update(body);

    let expected: String = mac.finalize().into_bytes().iter().map(|byte| format!("{byte:02x}")).collect();

    // 4. One of Stripe's must be the same. Constant-time compare, for the same reason as in require_rust_api_secret.
    let is_signature_correct = signatures
        .iter()
        .any(|signature| bool::from(signature.as_bytes().ct_eq(expected.as_bytes())));

    if !is_signature_correct {
        return Err(StripeError::InvalidSignature);
    }

    Ok(())
}
