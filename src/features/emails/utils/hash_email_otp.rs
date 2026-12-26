use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use sha2::{Digest, Sha256};

// Turns a one-time code into the value stored in the database (for example "accountDeletionCode"."codeHash").
// SHA-256 always gives the same hash for the same code, so checking a code hashes what the user typed
// and compares it with the stored hash. The code itself is never stored.
// The 32-byte hash is written as base64 text (43 characters) so it fits a TEXT column.
pub fn hash_email_otp(otp: &str) -> String {
    let hash = Sha256::digest(otp.as_bytes());
    URL_SAFE_NO_PAD.encode(hash)
}
