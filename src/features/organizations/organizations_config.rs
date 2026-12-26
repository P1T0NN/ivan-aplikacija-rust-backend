// How long an organization invitation stays valid. After that, accepting it fails with InvitationExpired,
// and inviting the same email again renews it (and sends a new email).
pub const ORGANIZATION_INVITATION_EXPIRES_IN_DAYS: i64 = 7;

// How long an archived (deleted) organization can still be restored by its owner.
// After that, the daily cron (crons.rs) deletes it and all its data for good.
// i32 because the SQL passes it to Postgres make_interval(days => ...), which takes an integer.
pub const ORGANIZATION_RESTORE_WINDOW_IN_DAYS: i32 = 30;
