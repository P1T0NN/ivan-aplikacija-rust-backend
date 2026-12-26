use chrono::{DateTime, Utc};
use serde::Deserialize;

pub struct Newsletter {
    pub email: String,
    pub subscribed_at: DateTime<Utc>,
    pub unsubscribed_at: Option<DateTime<Utc>>
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubscribeToNewsletterRequest {
    pub email: String
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnsubscribeToNewsletterRequest {
    pub email: String
}