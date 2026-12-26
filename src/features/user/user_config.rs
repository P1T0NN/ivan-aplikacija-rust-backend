// How long an account deletion code stays valid after it is emailed (shown in the email).
pub const ACCOUNT_DELETION_CODE_EXPIRES_IN_MINUTES: i64 = 10;

// How many wrong codes DELETE /me accepts before the code stops working and a new one must be requested.
// Together with the expiry, this keeps anyone from trying all 1,000,000 codes.
// i32 because "accountDeletionCode"."attempts" is an INTEGER.
pub const ACCOUNT_DELETION_CODE_MAX_ATTEMPTS: i32 = 5;
