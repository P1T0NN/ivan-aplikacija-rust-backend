use chrono::{DateTime, Utc};

use crate::features::user::user_types::UserId;

#[derive(serde::Deserialize)]
pub struct AffiliateCode(pub String);

pub struct Affiliate {
    pub user_id: UserId,
    pub affiliate_code: AffiliateCode,
    pub is_active: bool,
    pub created_at: DateTime<Utc>
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateAffiliateRequest {
    pub user_id: UserId,
    pub affiliate_code: AffiliateCode
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteAffiliateRequest {
    pub user_id: UserId
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateAffiliateStatusRequest {
    pub user_id: UserId,
    pub new_status: bool
}