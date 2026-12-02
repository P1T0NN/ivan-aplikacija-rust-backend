use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Serialize)]
pub struct User {
    pub id: String,
    pub name: String,
    pub email: String,
    pub email_verified: bool,
    pub image: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>
}

#[derive(Deserialize, garde::Validate)]
pub struct FetchUsersRequest {
    #[garde(range(min = 1))]
    pub page: i32
}

#[derive(Serialize)]
pub struct FetchUsersResponse {
    pub users: Vec<User>,
    pub total: i64,
    pub page_size: i64,
    pub next_page: Option<i32>,
}

