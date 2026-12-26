use serde::Deserialize;

use crate::features::translations::translations_types::Locale;

/// Body the Better Auth server sends to Rust from its emailOTP plugin's `sendVerificationOTP({ email, otp })`,
/// plus how long the code works (the plugin's `expiresIn`, in minutes) and the frontend's locale:
/// { "email": "...", "code": "004271", "expiresInMinutes": 5, "locale": "en" }.
#[derive(Deserialize, garde::Validate)]
#[serde(rename_all = "camelCase")]
pub struct SendSignInCodeEmailRequest {
    // 254 characters is the longest email address the email standard allows.
    #[garde(email, length(max = 254))]
    pub email: String,
    // Kept as a string, not a number, so leading zeros are not lost.
    #[garde(pattern(r"^[0-9]{6}$"))]
    pub code: String,
    // Shown in the email ("It works for 5 minutes"), so it always matches Better Auth's setting.
    #[garde(range(min = 1, max = 60))]
    pub expires_in_minutes: u32,
    // Language of the email, e.g. "en". Missing or unknown falls back to English (see `Locale`).
    // serde already limits it to known languages, so garde has nothing left to check.
    #[serde(default)]
    #[garde(skip)]
    pub locale: Locale,
}
