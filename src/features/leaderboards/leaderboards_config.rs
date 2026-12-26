// The finishing places that can get a prize. Only first place for now.
// To also offer 2nd and 3rd place, change this to &[1, 2, 3]: the check of the request reads this list, and the
// database already stores one prize per place.
pub const LEADERBOARD_REWARD_PLACES: &[i32] = &[1];

// The longest prize text, in characters.
pub const MAX_LEADERBOARD_PRIZE_LENGTH: usize = 100;

// How many "you won" messages the app gets at once, and how many it can mark as seen in one request.
pub const UNSEEN_AWARDS_LIMIT: i64 = 10;
