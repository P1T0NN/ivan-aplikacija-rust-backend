use reqwest::RequestBuilder;
use serde::de::DeserializeOwned;

use crate::{
    clock::clock_utils::clock_now,
    env_config::StripeConfig,
    features::stripe::{
        stripe_config::{STRIPE_API_URL, STRIPE_API_VERSION, STRIPE_TIMEOUT},
        stripe_errors::StripeError,
        stripe_types::{StripeErrorResponse, StripeEvent},
        utils::verify_stripe_signature::verify_stripe_signature,
    },
};

// The only place that sends requests to Stripe and reads the events Stripe sends us. Clones share one HTTP connection pool.
// No Debug on purpose: it would print the secrets.
#[derive(Clone)]
pub struct StripeClient {
    http: reqwest::Client,
    /// STRIPE_API_URL. The tests point it at a fake Stripe.
    pub api_url: String,
    secret_key: String,
    webhook_secret: String,
    /// The monthly price of one organization.
    pub price_id: String,
    /// The website's address, where Stripe sends people back to.
    pub redirect_url: String,
}

impl StripeClient {
    pub fn new(config: StripeConfig) -> Self {
        Self {
            http: reqwest::Client::new(),
            api_url: STRIPE_API_URL.to_string(),
            secret_key: config.secret_key,
            webhook_secret: config.webhook_secret,
            price_id: config.price_id,
            redirect_url: config.redirect_url,
        }
    }

    // Reads something from Stripe, like get("/v1/subscriptions", &[("customer", "cus_123")]). Changes nothing there.
    // `T` is the type to read the answer into. It only needs the fields we use.
    pub async fn get<T: DeserializeOwned>(&self, path: &str, query: &[(&str, &str)]) -> Result<T, StripeError> {
        self.send(self.http.get(format!("{}{path}", self.api_url)).query(query)).await
    }

    // Creates or changes something in Stripe. Stripe takes form fields, not JSON, and writes nested ones with brackets:
    // ("metadata[organizationId]", "...").
    pub async fn post<T: DeserializeOwned>(&self, path: &str, form: &[(&str, &str)]) -> Result<T, StripeError> {
        self.send(self.http.post(format!("{}{path}", self.api_url)).form(form)).await
    }

    // Removes something in Stripe. For a subscription that means: cancel it right away. Returns it as it is afterwards.
    pub async fn delete<T: DeserializeOwned>(&self, path: &str) -> Result<T, StripeError> {
        self.send(self.http.delete(format!("{}{path}", self.api_url))).await
    }

    // Reads an event that was sent to our webhook, after checking that it really comes from Stripe.
    // `signature_header` is the "Stripe-Signature" header, `body` the exact bytes that were sent.
    // InvalidSignature if it doesn't come from Stripe.
    pub fn read_event(&self, signature_header: &str, body: &[u8]) -> Result<StripeEvent, StripeError> {
        verify_stripe_signature(&self.webhook_secret, signature_header, body, clock_now())?;

        match serde_json::from_slice(body) {
            Ok(event) => Ok(event),
            Err(error) => Err(StripeError::UnreadableEvent(error)),
        }
    }

    // Unreachable if Stripe can't be reached, takes too long or answers with something unexpected,
    // Refused if it answers with an error.
    async fn send<T: DeserializeOwned>(&self, request: RequestBuilder) -> Result<T, StripeError> {
        let response = request
            .bearer_auth(&self.secret_key)
            .header("Stripe-Version", STRIPE_API_VERSION)
            .timeout(STRIPE_TIMEOUT)
            .send()
            .await?;

        let status = response.status();

        if !status.is_success() {
            let answer = response.json::<StripeErrorResponse>().await?;

            return Err(StripeError::Refused {
                status: status.as_u16(),
                message: answer.error.message.unwrap_or_default(),
            });
        }

        Ok(response.json::<T>().await?)
    }
}
