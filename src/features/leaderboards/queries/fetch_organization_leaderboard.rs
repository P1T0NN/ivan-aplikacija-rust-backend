use chrono::NaiveDate;
use sqlx::PgPool;
use uuid::Uuid;

use crate::features::{
    leaderboards::{
        helpers::{
            get_leaderboard_winners::get_leaderboard_winners,
            get_organization_leaderboard::get_organization_leaderboard, get_team_standings::get_team_standings,
        },
        leaderboards_errors::LeaderboardError,
        leaderboards_types::OrganizationLeaderboardPage,
    },
    organizations::{
        helpers::check_organization_membership::check_organization_membership,
        organizations_types::OrganizationPermission,
    },
    user::user_types::UserId,
};

// The caller reads one page of the organization's leaderboard for one month: its teams ranked against each other, the
// places of the teams they are in, who won that month's prizes, and whether they may edit it
// (`can_edit_leaderboard`: only the owner).
// `month` is any day of the month to show; None means this month, in the organization's time zone.
// Allowed for every member of the organization, also without the view_all_teams permission: they see the names and
// scores of all teams here, and `can_open` on each team says if they may open it.
// Organization(NotAMember) if the caller is not in the organization (or it is archived),
// NotFound if the organization has no leaderboard.
pub async fn fetch_organization_leaderboard(
    db: &PgPool,
    caller_id: &UserId,
    organization_id: Uuid,
    month: Option<NaiveDate>,
    limit: i64,
    offset: i64,
) -> Result<OrganizationLeaderboardPage, LeaderboardError> {
    // 1. The caller must be a member of the organization.
    let caller_membership = check_organization_membership(db, caller_id, organization_id).await?;

    // 2. Read the leaderboard and when the month starts and ends.
    let Some(leaderboard) = get_organization_leaderboard(db, organization_id, month).await? else {
        return Err(LeaderboardError::NotFound);
    };

    // 3. Read the page, plus the caller's own teams if they are on another page.
    let can_view_all_teams = caller_membership.has_permission(OrganizationPermission::ViewAllTeams);
    let rows =
        get_team_standings(db, organization_id, caller_id, can_view_all_teams, &leaderboard, limit, offset).await?;

    // 4. The caller's teams go in `your_teams`, and every row of this page in `standings`. A team can be in both.
    let mut standings = Vec::new();
    let mut your_teams = Vec::new();

    for row in rows {
        if row.is_your_team {
            your_teams.push(row.clone());
        }

        if row.is_on_page {
            standings.push(row);
        }
    }

    // 5. Read who won the month's prizes.
    let winners = get_leaderboard_winners(db, caller_id, leaderboard.id, leaderboard.month).await?;

    Ok(OrganizationLeaderboardPage {
        leaderboard,
        standings,
        your_teams,
        winners,
        can_edit_leaderboard: caller_membership.is_owner,
    })
}
