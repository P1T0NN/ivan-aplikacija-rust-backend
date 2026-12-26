use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::features::translations::translations_types::Locale;

// Better Auth user IDs are text. `transparent` makes serde and sqlx treat it exactly like the inner String.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, sqlx::Type)]
#[serde(transparent)]
#[sqlx(transparent)]
pub struct UserId(pub String);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct User {
    pub id: UserId,
    pub name: String,
    pub email: String,
    pub email_verified: bool,
    pub image: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>
}

#[derive(Deserialize, garde::Validate)]
#[serde(rename_all = "camelCase")]
pub struct FetchUsersRequest {
    #[garde(range(min = 1))]
    pub page: i32
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FetchUsersResponse {
    pub users: Vec<User>,
    pub total: i64,
    pub page_size: i64,
    pub next_page: Option<i32>,
}

// The JSON body of POST /me/account-deletion/code: { "locale": "en" }, or {} for English.
// Only the email's language: the code is sent to the caller's own account email, never to an address from the body.
#[derive(Deserialize, garde::Validate)]
#[serde(rename_all = "camelCase")]
pub struct RequestAccountDeletionCodeRequest {
    // Missing or unknown falls back to English (see `Locale`). serde already limits it to known languages.
    #[serde(default)]
    #[garde(skip)]
    pub locale: Locale,
}

// The JSON body of DELETE /me: { "code": "004271" }, the 6-digit code from the account deletion email.
// garde rejects anything that is not exactly 6 digits with a 422 on "code" before the database is asked.
// Kept as a string, not a number, so leading zeros are not lost.
#[derive(Deserialize, garde::Validate)]
#[serde(rename_all = "camelCase")]
pub struct DeleteUserAccountRequest {
    #[garde(pattern(r"^[0-9]{6}$"))]
    pub code: String,
}
