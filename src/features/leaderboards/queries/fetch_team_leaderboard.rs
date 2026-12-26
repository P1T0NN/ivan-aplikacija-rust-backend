use chrono::NaiveDate;
use sqlx::PgPool;
use uuid::Uuid;

use crate::features::{
    leaderboards::{
        helpers::{
            get_leaderboard_standings::get_leaderboard_standings, get_leaderboard_winners::get_leaderboard_winners,
            get_team_leaderboard::get_team_leaderboard,
        },
        leaderboards_errors::LeaderboardError,
        leaderboards_types::TeamLeaderboardPage,
    },
    organizations::helpers::check_organization_membership::check_organization_membership,
    teams::{helpers::require_team_visible::require_team_visible, utils::is_team_lead_or_owner::is_team_lead_or_owner},
    user::user_types::UserId,
};

// The caller reads one page of a team's leaderboard for one month, their own place on it, who won that month's
// prizes, and whether they may edit it (`can_edit_leaderboard`: the team's lead or the owner).
// `month` is any day of the month to show; None means this month, in the organization's time zone.
// Allowed for anyone who may see the team: its members, and anyone with the view_all_teams permission
// (the owner always has it).
// Organization(NotAMember) if the caller is not in the organization (or it is archived),
// Team(NotFound) if the caller may not see the team,
// NotFound if the team is not in this organization or has no leaderboard.
pub async fn fetch_team_leaderboard(
    db: &PgPool,
    caller_id: &UserId,
    organization_id: Uuid,
    team_id: Uuid,
    month: Option<NaiveDate>,
    limit: i64,
    offset: i64,
) -> Result<TeamLeaderboardPage, LeaderboardError> {
    // 1. The caller must be a member of the organization and see the team.
    let caller_membership = check_organization_membership(db, caller_id, organization_id).await?;
    require_team_visible(db, caller_id, &caller_membership, team_id).await?;

    // 2. Read the leaderboard and when the month starts and ends.
    let Some(leaderboard) = get_team_leaderboard(db, organization_id, team_id, month).await? else {
        return Err(LeaderboardError::NotFound);
    };

    // 3. Read the page, plus the caller's own row if it is on another page.
    let rows = get_leaderboard_standings(db, team_id, caller_id, &leaderboard, limit, offset).await?;

    // 4. The caller's row goes in `you`, and every row of this page in `standings`. The caller's can be in both.
    let mut standings = Vec::new();
    let mut you = None;

    for row in rows {
        if row.is_you {
            you = Some(row.clone());
        }

        if row.is_on_page {
            standings.push(row);
        }
    }

    // 5. Read who won the month's prizes.
    let winners = get_leaderboard_winners(db, caller_id, leaderboard.id, leaderboard.month).await?;

    let can_edit_leaderboard = is_team_lead_or_owner(caller_membership.is_owner, &leaderboard.lead_id, caller_id);

    Ok(TeamLeaderboardPage { leaderboard, standings, you, winners, can_edit_leaderboard })
}
