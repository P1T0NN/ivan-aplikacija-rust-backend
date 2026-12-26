use crate::features::leaderboards::{
    leaderboards_config::LEADERBOARD_REWARD_PLACES, leaderboards_types::LeaderboardReward,
};

// Garde custom validator for a leaderboard's prizes.
// Registered on a field with `#[garde(custom(validate_leaderboard_rewards))]`.
// Every place must be in LEADERBOARD_REWARD_PLACES and can be used only once, and a prize can't be only spaces.
// None (the prizes were not sent) and an empty list (no prizes) are both fine.
pub fn validate_leaderboard_rewards(rewards: &Option<Vec<LeaderboardReward>>, _context: &()) -> garde::Result {
    let Some(rewards) = rewards else {
        return Ok(());
    };

    let mut used_places = Vec::new();

    for reward in rewards {
        if !LEADERBOARD_REWARD_PLACES.contains(&reward.place) {
            return Err(garde::Error::new("this place can't have a prize"));
        }

        if used_places.contains(&reward.place) {
            return Err(garde::Error::new("a place can have only one prize"));
        }

        if reward.prize.trim().is_empty() {
            return Err(garde::Error::new("the prize can't be blank"));
        }

        used_places.push(reward.place);
    }

    Ok(())
}
