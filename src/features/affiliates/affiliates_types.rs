use chrono::{DateTime, Utc};

#[derive(serde::Deserialize)]
pub struct AffiliateCode(pub String);

pub struct Affiliate {
    pub user_id: String,
    pub affiliate_code: AffiliateCode,
    pub is_active: bool,
    pub created_at: DateTime<Utc>
}

#[derive(serde::Deserialize)]
pub struct CreateAffiliateRequest {
    pub user_id: String,
    pub affiliate_code: AffiliateCode
}

#[derive(serde::Deserialize)]
pub struct DeleteAffiliateRequest {
    pub user_id: String
}

#[derive(serde::Deserialize)]
pub struct UpdateAffiliateStatusRequest {
    pub user_id: String,
    pub new_status: bool
}