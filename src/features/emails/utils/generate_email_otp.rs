// Makes a new one-time code for an email: 6 digits, "000000" to "999999", leading zeros kept ("004271").
// rand::random_range uses rand's thread generator, which is cryptographically secure, so the code can't be predicted.
// 6 digits can be guessed by trying them all, so every place that checks a code must also limit the attempts
// (see ACCOUNT_DELETION_CODE_MAX_ATTEMPTS) and let it expire.
// The code itself only goes into the email; the database stores its hash (hash_email_otp).
pub fn generate_email_otp() -> String {
    let number: u32 = rand::random_range(0..1_000_000);
    format!("{number:06}")
}
