// Reading a team's and an organization's leaderboard: which sales count for a month, in the organization's time zone, and how members and teams are ranked.
// Every table used here is a TEMP copy on the test's only connection, so the real tables are never read or changed.
use chrono::{DateTime, NaiveDate, Utc};
use rust_starting_template::features::{
    leaderboards::{
        helpers::{
            get_leaderboard_standings::get_leaderboard_standings,
            get_organization_leaderboard::get_organization_leaderboard, get_team_leaderboard::get_team_leaderboard,
            get_team_standings::get_team_standings,
        },
        leaderboards_types::{LeaderboardMetric, LeaderboardStanding, TeamStanding},
    },
    user::user_types::UserId,
};
use sqlx::{PgPool, postgres::PgPoolOptions};
use uuid::Uuid;

const ORGANIZATION: Uuid = Uuid::from_u128(1);
const TEAM: Uuid = Uuid::from_u128(4);

#[tokio::test]
async fn month_starts_and_ends_at_midnight_in_the_organizations_time_zone() {
    let db = leaderboard_test_pool().await;

    // Any day of the month picks it. New York moves its clock in March 2026: UTC-5 at the start, UTC-4 at the end.
    let leaderboard = get_team_leaderboard(&db, ORGANIZATION, TEAM, Some(day(2026, 3, 17))).await.unwrap().unwrap();
    assert_eq!(leaderboard.month, day(2026, 3, 1));
    assert_eq!(leaderboard.month_start, moment("2026-03-01T05:00:00Z"));
    assert_eq!(leaderboard.month_end, moment("2026-04-01T04:00:00Z"));
    // The team was created at 2026-02-01T02:00:00Z, which was still January in New York.
    assert_eq!(leaderboard.first_month, day(2026, 1, 1));
    assert_eq!(leaderboard.member_count, 4);
    assert_eq!(leaderboard.metric, LeaderboardMetric::Money);

    let leaderboard = get_team_leaderboard(&db, ORGANIZATION, TEAM, None).await.unwrap().unwrap();
    assert_eq!(leaderboard.month, leaderboard.current_month);

    // The same team in another organization, and a team that doesn't exist.
    assert!(get_team_leaderboard(&db, Uuid::from_u128(9), TEAM, None).await.unwrap().is_none());
    assert!(get_team_leaderboard(&db, ORGANIZATION, Uuid::from_u128(9), None).await.unwrap().is_none());
}

#[tokio::test]
async fn members_are_ranked_by_money_or_by_number_of_sales() {
    let db = leaderboard_test_pool().await;

    // Sales one second outside the month, of another team, and of someone who is not in the team don't count.
    let by_money = march(&db, "ana", LeaderboardMetric::Money, 15, 0).await;
    assert_eq!(summary(&by_money), [("bob", 1, 500), ("ana", 2, 300), ("cid", 3, 0), ("eva", 3, 0)]);
    assert!(by_money.iter().all(|standing| standing.is_on_page));
    assert!(by_money.iter().all(|standing| standing.is_you == (standing.user_id.0 == "ana")));

    let by_sales = march(&db, "ana", LeaderboardMetric::Sales, 15, 0).await;
    assert_eq!(summary(&by_sales), [("ana", 1, 2), ("bob", 2, 1), ("cid", 3, 0), ("eva", 3, 0)]);
}

#[tokio::test]
async fn own_place_is_included_on_every_page() {
    let db = leaderboard_test_pool().await;

    let second_page = march(&db, "bob", LeaderboardMetric::Money, 2, 2).await;
    assert_eq!(summary(&second_page), [("bob", 1, 500), ("cid", 3, 0), ("eva", 3, 0)]);
    assert!(second_page[0].is_you && !second_page[0].is_on_page);
    assert!(second_page[1].is_on_page && second_page[2].is_on_page);

    // Someone who is not in the team (like the owner) gets only the page.
    let first_page = march(&db, "dan", LeaderboardMetric::Money, 2, 0).await;
    assert_eq!(summary(&first_page), [("bob", 1, 500), ("ana", 2, 300)]);
    assert!(march(&db, "dan", LeaderboardMetric::Money, 2, 4).await.is_empty());
}

#[tokio::test]
async fn teams_are_ranked_on_the_organizations_leaderboard() {
    let db = leaderboard_test_pool().await;

    let leaderboard = get_organization_leaderboard(&db, ORGANIZATION, Some(day(2026, 3, 17))).await.unwrap().unwrap();
    assert_eq!((leaderboard.name.as_str(), leaderboard.team_count), ("Test", 3));
    assert_eq!(leaderboard.month_start, moment("2026-03-01T05:00:00Z"));
    assert_eq!(leaderboard.month_end, moment("2026-04-01T04:00:00Z"));
    assert!(get_organization_leaderboard(&db, Uuid::from_u128(9), None).await.unwrap().is_none());

    // Every sale recorded for a team counts, also dan's, who is not in it. The sale without a team counts for nobody.
    let by_money = march_teams(&db, "ana", LeaderboardMetric::Money, 15, 0).await;
    assert_eq!(team_summary(&by_money), [("Team", 1, 9800), ("Other", 2, 9000), ("Empty", 3, 0)]);
    assert!(by_money.iter().all(|standing| standing.is_on_page && standing.is_your_team == (standing.team_id == TEAM)));

    // Without the view_all_teams permission only the caller's own team can be opened, and with it every team.
    assert!(by_money.iter().all(|standing| standing.can_open == standing.is_your_team));
    let leaderboard = get_organization_leaderboard(&db, ORGANIZATION, Some(day(2026, 3, 1))).await.unwrap().unwrap();
    let all_teams = get_team_standings(&db, ORGANIZATION, &UserId("dan".into()), true, &leaderboard, 15, 0).await.unwrap();
    assert!(all_teams.len() == 3 && all_teams.iter().all(|standing| standing.can_open && !standing.is_your_team));

    let by_sales = march_teams(&db, "ana", LeaderboardMetric::Sales, 15, 0).await;
    assert_eq!(team_summary(&by_sales), [("Team", 1, 4), ("Other", 2, 1), ("Empty", 3, 0)]);

    // The caller's team is included on every page. Someone who is in no team gets only the page.
    let second_page = march_teams(&db, "ana", LeaderboardMetric::Money, 1, 1).await;
    assert_eq!(team_summary(&second_page), [("Team", 1, 9800), ("Other", 2, 9000)]);
    assert!(!second_page[0].is_on_page && second_page[1].is_on_page);
    assert_eq!(team_summary(&march_teams(&db, "dan", LeaderboardMetric::Money, 1, 1).await), [("Other", 2, 9000)]);
}

async fn march_teams(db: &PgPool, caller: &str, metric: LeaderboardMetric, limit: i64, offset: i64) -> Vec<TeamStanding> {
    let mut leaderboard = get_organization_leaderboard(db, ORGANIZATION, Some(day(2026, 3, 1))).await.unwrap().unwrap();
    leaderboard.metric = metric;
    get_team_standings(db, ORGANIZATION, &UserId(caller.into()), false, &leaderboard, limit, offset).await.unwrap()
}

fn team_summary(standings: &[TeamStanding]) -> Vec<(&str, i64, i64)> {
    standings.iter().map(|s| (s.name.as_str(), s.rank, s.score)).collect()
}

async fn march(db: &PgPool, caller: &str, metric: LeaderboardMetric, limit: i64, offset: i64) -> Vec<LeaderboardStanding> {
    let mut leaderboard = get_team_leaderboard(db, ORGANIZATION, TEAM, Some(day(2026, 3, 1))).await.unwrap().unwrap();
    leaderboard.metric = metric;
    get_leaderboard_standings(db, TEAM, &UserId(caller.into()), &leaderboard, limit, offset).await.unwrap()
}

fn summary(standings: &[LeaderboardStanding]) -> Vec<(&str, i64, i64)> {
    standings.iter().map(|s| (s.name.as_str(), s.rank, s.score)).collect()
}

fn day(year: i32, month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, day).unwrap()
}

fn moment(text: &str) -> DateTime<Utc> {
    text.parse().unwrap()
}

/// An organization in New York with three teams. ana, bob, cid and eva are in "Team", dan is not. The others are empty.
async fn leaderboard_test_pool() -> PgPool {
    dotenvy::dotenv().ok();
    let database_url = std::env::var("DATABASE_URL").unwrap();
    PgPoolOptions::new()
        .max_connections(1)
        .after_connect(|connection, _| {
            Box::pin(async move {
                // Creates empty temporary copies of the tables, which hide the real ones on this connection, and fills them.
                sqlx::raw_sql(
                    r#"
                    CREATE TEMP TABLE "user" (LIKE public."user" INCLUDING ALL);
                    CREATE TEMP TABLE "organization" (LIKE public."organization" INCLUDING ALL);
                    CREATE TEMP TABLE "team" (LIKE public."team" INCLUDING ALL);
                    CREATE TEMP TABLE "teamMember" (LIKE public."teamMember" INCLUDING ALL);
                    CREATE TEMP TABLE "leaderboard" (LIKE public."leaderboard" INCLUDING ALL);
                    CREATE TEMP TABLE "sale" (LIKE public."sale" INCLUDING ALL);

                    INSERT INTO pg_temp."user" ("id", "name", "email", "emailVerified", "createdAt", "updatedAt")
                    SELECT id, id, id || '@example.test', true, now(), now()
                    FROM unnest(ARRAY['ana', 'bob', 'cid', 'dan', 'eva']) AS id;

                    INSERT INTO pg_temp."organization" ("id", "name", "slug", "timeZone")
                    VALUES ('00000000-0000-0000-0000-000000000001', 'Test', 'test', 'America/New_York');

                    INSERT INTO pg_temp."team" ("id", "organizationId", "name", "leadId", "createdAt")
                    VALUES ('00000000-0000-0000-0000-000000000004', '00000000-0000-0000-0000-000000000001', 'Team', 'ana',
                            '2026-02-01T02:00:00Z'),
                        ('00000000-0000-0000-0000-000000000005', '00000000-0000-0000-0000-000000000001', 'Other', 'eva',
                            '2026-02-01T02:00:00Z'),
                        ('00000000-0000-0000-0000-000000000008', '00000000-0000-0000-0000-000000000001', 'Empty', 'eva',
                            '2026-02-01T02:00:00Z');

                    INSERT INTO pg_temp."teamMember" ("teamId", "organizationId", "userId")
                    SELECT '00000000-0000-0000-0000-000000000004', '00000000-0000-0000-0000-000000000001', id
                    FROM unnest(ARRAY['ana', 'bob', 'cid', 'eva']) AS id;

                    INSERT INTO pg_temp."leaderboard" ("id", "organizationId", "teamId", "name", "metric")
                    VALUES ('00000000-0000-0000-0000-000000000006', '00000000-0000-0000-0000-000000000001',
                        '00000000-0000-0000-0000-000000000004', 'Team', 'money'),
                        -- The organization's own, without a team.
                        ('00000000-0000-0000-0000-000000000007', '00000000-0000-0000-0000-000000000001', NULL, 'Test', 'money');

                    INSERT INTO pg_temp."sale" ("id", "organizationId", "userId", "name", "teamId", "amount", "createdAt")
                    SELECT gen_random_uuid(), '00000000-0000-0000-0000-000000000001', seller, seller, team::uuid, amount, at::timestamptz
                    FROM (VALUES
                        -- March in New York: its first and last second, and one in the middle.
                        ('ana', '00000000-0000-0000-0000-000000000004', 100, '2026-03-01T05:00:00Z'),
                        ('ana', '00000000-0000-0000-0000-000000000004', 200, '2026-04-01T03:59:59Z'),
                        ('bob', '00000000-0000-0000-0000-000000000004', 500, '2026-03-15T12:00:00Z'),
                        -- Still February, and already April.
                        ('cid', '00000000-0000-0000-0000-000000000004', 9000, '2026-03-01T04:59:59Z'),
                        ('cid', '00000000-0000-0000-0000-000000000004', 9000, '2026-04-01T04:00:00Z'),
                        -- Another team, no team, and a seller who is not in the team.
                        ('eva', '00000000-0000-0000-0000-000000000005', 9000, '2026-03-15T12:00:00Z'),
                        ('eva', NULL, 9000, '2026-03-15T12:00:00Z'),
                        ('dan', '00000000-0000-0000-0000-000000000004', 9000, '2026-03-15T12:00:00Z')
                    ) AS "sales" (seller, team, amount, at);
                    "#,
                )
                .execute(connection)
                .await?;
                Ok(())
            })
        })
        .connect(&database_url)
        .await
        .unwrap()
}
