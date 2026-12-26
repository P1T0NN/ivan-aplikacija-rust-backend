use chrono_tz::{America, Tz};

// The time zone an organization gets when none is picked.
// The database has the same default for "organization"."timeZone", so change it there too (with a migration).
// The short list of time zones people pick from is only in the app. Rust accepts every time zone that exists.
pub const DEFAULT_TIME_ZONE: Tz = America::New_York;
