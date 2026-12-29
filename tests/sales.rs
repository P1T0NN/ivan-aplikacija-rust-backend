// Recording a sale, what the "Record a Sale" page can pick from, and the organization's currency.
// Every table used here is a TEMP copy on the test's only connection, so the real tables are never read or changed.
use std::collections::HashMap;

use rust_starting_template::errors::AppError;
use rust_starting_template::state::AppState;
use rust_starting_template::utils::time_zones::time_zones_config::DEFAULT_TIME_ZONE;
use rust_starting_template::features::{
    auth::auth_types::JwksCache,
    background_queue::background_queue_types::BackgroundQueue,
    jobs::jobs_types::JobQueue,
    organizations::{
        mutations::create_organization::create_organization,
        organizations_errors::OrganizationError,
        organizations_types::{CreateOrganizationRequest, OrganizationCurrency, OrganizationPermission},
        queries::fetch_organization::fetch_organization,
    },
    sales::{
        mutations::{
            create_sale_field::create_sale_field, delete_sale::delete_sale, delete_sale_field::delete_sale_field,
            record_sale::record_sale,
            reorder_sale_fields::reorder_sale_fields, update_sale_field::update_sale_field,
        },
        queries::{
            fetch_daily_sales_totals::fetch_daily_sales_totals,
            fetch_my_sale_organizations::fetch_my_sale_organizations, fetch_sale_fields::fetch_sale_fields,
            fetch_sales_for_member::fetch_sales_for_member,
            fetch_sales_for_organization::fetch_sales_for_organization, fetch_sales_for_team::fetch_sales_for_team,
        },
        sales_errors::SaleError,
        sales_routes::sales_routes,
        sales_types::{
            DailySalesTotalsFilters, FetchSalesForMemberQuery, FetchSalesForOrganizationQuery, FetchSalesForTeamQuery, MemberSalesFilters,
            OrganizationSalesFilters, SaleFieldType, SalesSort, SalesTotals, TeamSalesFilters,
        },
    },
    teams::{queries::fetch_team::fetch_team, teams_errors::TeamError},
    user::user_types::UserId,
};
use serde_json::json;
use sqlx::{PgPool, postgres::PgPoolOptions};
use uuid::Uuid;

const ORGANIZATION: Uuid = Uuid::from_u128(1);
const TEAM: Uuid = Uuid::from_u128(4);
const OTHER_TEAM: Uuid = Uuid::from_u128(5);

#[tokio::test]
async fn member_records_a_sale_for_their_team() {
    let db = sales_test_pool().await;

    record_sale(&db, &UserId("seller".into()), ORGANIZATION, Some(TEAM), 1250, &HashMap::new()).await.unwrap();

    // Reads the only sale in the temporary table. Changes nothing.
    let sale = sqlx::query!(r#"SELECT "organizationId", "userId", "name", "teamId", "amount" FROM "sale""#)
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!((sale.organizationId, sale.teamId, sale.amount), (ORGANIZATION, Some(TEAM), 1250));
    assert_eq!((sale.userId.as_deref(), sale.name.as_str()), (Some("seller"), "seller"));
}

#[tokio::test]
async fn sale_needs_one_of_the_sellers_teams_unless_they_are_in_none() {
    let db = sales_test_pool().await;
    let (seller, loner) = (UserId("seller".into()), UserId("loner".into()));

    let refused = record_sale(&db, &seller, ORGANIZATION, None, 1, &HashMap::new()).await;
    assert!(matches!(refused, Err(SaleError::TeamRequired)), "{refused:?}");
    // "seller" is not in the second team, and "loner" is in no team at all.
    for caller in [&seller, &loner] {
        let refused = record_sale(&db, caller, ORGANIZATION, Some(OTHER_TEAM), 1, &HashMap::new()).await;
        assert!(matches!(refused, Err(SaleError::InvalidTeam)), "{caller:?}: {refused:?}");
    }
    assert_eq!(sale_count(&db).await, 0);

    record_sale(&db, &loner, ORGANIZATION, None, 1, &HashMap::new()).await.unwrap();
    assert_eq!(sale_count(&db).await, 1);
}

#[tokio::test]
async fn sale_is_refused_for_outsiders_archived_organizations_and_bad_amounts() {
    let db = sales_test_pool().await;
    let seller = UserId("seller".into());

    for amount in [0, -1, 10_000_000_001] {
        let refused = record_sale(&db, &seller, ORGANIZATION, Some(TEAM), amount, &HashMap::new()).await;
        assert!(matches!(refused, Err(SaleError::InvalidAmount)), "{amount}: {refused:?}");
    }

    let refused = record_sale(&db, &UserId("outsider".into()), ORGANIZATION, None, 1, &HashMap::new()).await;
    assert!(matches!(refused, Err(SaleError::Organization(OrganizationError::NotAMember))), "{refused:?}");

    // Archives the test organization. Changes one row in the temporary table and returns nothing.
    sqlx::query!(r#"UPDATE "organization" SET "archivedAt" = now()"#).execute(&db).await.unwrap();
    let refused = record_sale(&db, &seller, ORGANIZATION, Some(TEAM), 1, &HashMap::new()).await;
    assert!(matches!(refused, Err(SaleError::Organization(OrganizationError::NotAMember))), "{refused:?}");
    assert!(fetch_my_sale_organizations(&db, &seller, false).await.unwrap().is_empty());
    assert_eq!(sale_count(&db).await, 0);
}

#[tokio::test]
async fn sale_organizations_list_only_the_callers_own_teams() {
    let db = sales_test_pool().await;

    // Checked as JSON, exactly as the app receives it.
    let organizations = fetch_my_sale_organizations(&db, &UserId("seller".into()), false).await.unwrap();
    assert_eq!(
        serde_json::to_value(&organizations).unwrap(),
        json!([{ "id": ORGANIZATION, "name": "Test", "currency": "USD", "teams": [{ "id": TEAM, "name": "Team" }], "fields": [] }])
    );

    let organizations = fetch_my_sale_organizations(&db, &UserId("loner".into()), false).await.unwrap();
    assert_eq!(serde_json::to_value(&organizations).unwrap()[0]["teams"], json!([]));
    assert!(fetch_my_sale_organizations(&db, &UserId("outsider".into()), false).await.unwrap().is_empty());
}

#[tokio::test]
async fn members_sales_are_listed_newest_first_page_by_page() {
    let db = sales_test_pool().await;
    let all = MemberSalesFilters::default();
    let (seller, loner) = (UserId("seller".into()), UserId("loner".into()));
    for amount in [100, 200, 300] {
        record_sale(&db, &seller, ORGANIZATION, Some(TEAM), amount, &HashMap::new()).await.unwrap();
    }
    // Another member's sale, which must not be in the list.
    record_sale(&db, &loner, ORGANIZATION, None, 999, &HashMap::new()).await.unwrap();

    let page = fetch_sales_for_member(&db, &seller, ORGANIZATION, &seller, &all, 2, 0).await.unwrap();
    let amounts: Vec<_> = page.sales.iter().map(|sale| sale.amount).collect();
    assert_eq!((amounts, page.total, page.total_amount), (vec![300, 200], 3, 600));
    assert_eq!((page.sales[0].team_id, page.sales[0].team_name.as_deref()), (Some(TEAM), Some("Team")));
    let page = fetch_sales_for_member(&db, &seller, ORGANIZATION, &seller, &all, 2, 2).await.unwrap();
    assert_eq!((page.sales.len(), page.sales[0].amount, page.total), (1, 100, 3));

    // A sale without a team is listed too.
    let page = fetch_sales_for_member(&db, &loner, ORGANIZATION, &loner, &all, 15, 0).await.unwrap();
    assert_eq!((page.sales.len(), page.total, page.teams.len()), (1, 1, 0));
    assert_eq!((page.sales[0].amount, page.sales[0].team_id, page.sales[0].team_name.as_deref()), (999, None, None));
}

#[tokio::test]
async fn members_sales_can_be_filtered_and_sorted() {
    let db = sales_test_pool().await;
    // "lead" is in both teams.
    let lead = UserId("lead".into());
    for (amount, team) in [(100, TEAM), (300, TEAM), (200, OTHER_TEAM)] {
        record_sale(&db, &lead, ORGANIZATION, Some(team), amount, &HashMap::new()).await.unwrap();
    }
    // Moves the sales to fixed times: 100 to the last moment of November, 300 to the first of December,
    // 200 to December 10th. Changes three rows in the temporary table and returns nothing.
    sqlx::query!(
        r#"
        UPDATE "sale" SET "createdAt" = CASE "amount"
            WHEN 100 THEN '2026-11-30T23:59:59Z'::timestamptz
            WHEN 300 THEN '2026-12-01T00:00:00Z'::timestamptz
            ELSE '2026-12-10T00:00:00Z'::timestamptz
        END
        "#
    )
    .execute(&db)
    .await
    .unwrap();
    let (december, december_10) = ("2026-12-01T00:00:00Z".parse().ok(), "2026-12-10T00:00:00Z".parse().ok());

    // (filters, the amounts in order). `from` keeps its own moment, `to` does not.
    let cases = [
        (MemberSalesFilters::default(), vec![200, 300, 100]),
        (MemberSalesFilters { sort: SalesSort::Oldest, ..Default::default() }, vec![100, 300, 200]),
        (MemberSalesFilters { sort: SalesSort::HighestAmount, ..Default::default() }, vec![300, 200, 100]),
        (MemberSalesFilters { sort: SalesSort::LowestAmount, ..Default::default() }, vec![100, 200, 300]),
        (MemberSalesFilters { from: december, ..Default::default() }, vec![200, 300]),
        (MemberSalesFilters { to: december, ..Default::default() }, vec![100]),
        (MemberSalesFilters { from: december, to: december_10, ..Default::default() }, vec![300]),
        (MemberSalesFilters { team_id: Some(TEAM), ..Default::default() }, vec![300, 100]),
        (MemberSalesFilters { team_id: Some(TEAM), from: december, ..Default::default() }, vec![300]),
        (MemberSalesFilters { team_id: Some(ORGANIZATION), ..Default::default() }, vec![]),
    ];

    for (filters, expected) in cases {
        let page = fetch_sales_for_member(&db, &lead, ORGANIZATION, &lead, &filters, 15, 0).await.unwrap();
        let amounts: Vec<_> = page.sales.iter().map(|sale| sale.amount).collect();
        assert_eq!(amounts, expected, "{filters:?}");
        assert_eq!((page.total, page.total_amount), (expected.len() as i64, expected.iter().sum()), "{filters:?}");
        // The team filter's options never change with the filters.
        let teams: Vec<_> = page.teams.iter().map(|team| team.name.as_str()).collect();
        assert_eq!(teams, vec!["Other", "Team"], "{filters:?}");
    }

    // The totals cover every page, not only the one that was read.
    let page = fetch_sales_for_member(&db, &lead, ORGANIZATION, &lead, &MemberSalesFilters::default(), 1, 0).await.unwrap();
    assert_eq!((page.sales.len(), page.total, page.total_amount), (1, 3, 600));
}

#[tokio::test]
async fn members_sales_period_is_at_most_366_days() {
    let db = sales_test_pool().await;
    let seller = UserId("seller".into());
    let read = async |from: &str, to: &str| {
        let filters = MemberSalesFilters { from: from.parse().ok(), to: to.parse().ok(), ..Default::default() };
        assert!(filters.from.is_some() && filters.to.is_some(), "{from} {to}");
        fetch_sales_for_member(&db, &seller, ORGANIZATION, &seller, &filters, 15, 0).await
    };

    // One day, 366 days, and 366 days with the extra hour of the day the clocks go back.
    for to in ["2026-01-02T00:00:00Z", "2027-01-02T00:00:00Z", "2027-01-02T01:00:00Z"] {
        let page = read("2026-01-01T00:00:00Z", to).await;
        assert!(page.is_ok(), "{to}: {page:?}");
    }

    let refused = read("2026-01-01T00:00:00Z", "2027-01-03T00:00:00Z").await;
    assert!(matches!(refused, Err(SaleError::PeriodTooLong)), "{refused:?}");
    for to in ["2026-01-01T00:00:00Z", "2025-12-31T00:00:00Z"] {
        let refused = read("2026-01-01T00:00:00Z", to).await;
        assert!(matches!(refused, Err(SaleError::InvalidPeriod)), "{to}: {refused:?}");
    }
}

#[test]
fn member_sales_query_string_is_read_like_the_app_sends_it() {
    let read = |query: &str| {
        axum::extract::Query::<FetchSalesForMemberQuery>::try_from_uri(&format!("/?{query}").parse().unwrap())
    };

    let query = read("page=1").unwrap().0;
    assert!(matches!(query.sort, SalesSort::Newest));
    assert!(query.from.is_none() && query.to.is_none() && query.team_id.is_none());

    // The time is what JavaScript's toISOString() makes, also with ":" escaped by URLSearchParams.
    let query = read(&format!("page=1&from=2026-12-01T00%3A00%3A00.000Z&teamId={TEAM}&sort=highest_amount")).unwrap().0;
    assert_eq!(query.from, "2026-12-01T00:00:00Z".parse().ok());
    assert_eq!(query.team_id, Some(TEAM));
    assert!(matches!(query.sort, SalesSort::HighestAmount));

    assert!(read("page=1&sort=team").is_err());
    assert!(read("page=1&from=december").is_err());
}

#[tokio::test]
async fn another_members_sales_need_the_view_member_sales_permission() {
    let db = sales_test_pool().await;
    let all = MemberSalesFilters::default();
    let (seller, loner, outsider) = (UserId("seller".into()), UserId("loner".into()), UserId("outsider".into()));
    record_sale(&db, &seller, ORGANIZATION, Some(TEAM), 100, &HashMap::new()).await.unwrap();

    let refused = fetch_sales_for_member(&db, &outsider, ORGANIZATION, &seller, &all, 15, 0).await;
    assert!(matches!(refused, Err(SaleError::Organization(OrganizationError::NotAMember))), "{refused:?}");
    let refused = fetch_sales_for_member(&db, &loner, ORGANIZATION, &seller, &all, 15, 0).await;
    assert!(matches!(refused, Err(SaleError::Organization(OrganizationError::InsufficientRole))), "{refused:?}");

    // Gives the members' role the view_member_sales permission. Adds one row to the temporary table, returns nothing.
    sqlx::query!(
        r#"
        INSERT INTO "organizationRolePermission" ("roleId", "permission")
        SELECT "id", 'view_member_sales' FROM "organizationRole"
        "#
    )
    .execute(&db)
    .await
    .unwrap();
    // Renames the seller after the sale: the page shows the current name of the member, not the caller's or the sale's.
    // Changes one row. Returns nothing.
    sqlx::query!(r#"UPDATE "user" SET "name" = 'New name' WHERE "id" = 'seller'"#).execute(&db).await.unwrap();
    let page = fetch_sales_for_member(&db, &loner, ORGANIZATION, &seller, &all, 15, 0).await.unwrap();
    assert_eq!((page.sales.len(), page.total, page.member_name.as_str()), (1, 1, "New name"));
    let none = MemberSalesFilters { team_id: Some(OTHER_TEAM), ..Default::default() };
    let page = fetch_sales_for_member(&db, &loner, ORGANIZATION, &seller, &none, 15, 0).await.unwrap();
    assert_eq!((page.total, page.member_name.as_str()), (0, "New name"));
    let refused = fetch_sales_for_member(&db, &loner, ORGANIZATION, &outsider, &all, 15, 0).await;
    assert!(matches!(refused, Err(SaleError::Organization(OrganizationError::MemberNotFound))), "{refused:?}");

    // Makes the role the owner role and takes its permissions away: the owner needs no permission row.
    // Changes one row, then deletes one row. Returns nothing.
    sqlx::query!(r#"UPDATE "organizationRole" SET "isOwner" = true, "isDefault" = false"#).execute(&db).await.unwrap();
    sqlx::query!(r#"DELETE FROM "organizationRolePermission""#).execute(&db).await.unwrap();
    let page = fetch_sales_for_member(&db, &loner, ORGANIZATION, &seller, &all, 15, 0).await.unwrap();
    assert_eq!(page.total, 1);
}

#[tokio::test]
async fn teams_sales_are_listed_with_their_sellers_filtered_and_sorted() {
    let db = sales_test_pool().await;
    let (lead, seller) = (UserId("lead".into()), UserId("seller".into()));

    // The sale of the other team and the one without a team never show up.
    for (caller, team, amount) in [
        (&seller, Some(TEAM), 100),
        (&lead, Some(TEAM), 300),
        (&seller, Some(TEAM), 200),
        (&lead, Some(OTHER_TEAM), 999),
        (&UserId("loner".into()), None, 999),
    ] {
        record_sale(&db, caller, ORGANIZATION, team, amount, &HashMap::new()).await.unwrap();
    }
    // Moves the sales of 100, 300 and 200 to November 30th, December 5th and December 20th. Returns nothing.
    sqlx::query!(
        r#"
        UPDATE "sale"
        SET "createdAt" = CASE "amount"
            WHEN 100 THEN '2026-11-30T12:00:00Z'::timestamptz
            WHEN 300 THEN '2026-12-05T12:00:00Z'::timestamptz
            ELSE '2026-12-20T12:00:00Z'::timestamptz
        END
        "#
    )
    .execute(&db)
    .await
    .unwrap();

    let (december, december_10) = ("2026-12-01T00:00:00Z".parse().ok(), "2026-12-10T00:00:00Z".parse().ok());
    for (filters, expected) in [
        (TeamSalesFilters::default(), vec![200, 300, 100]),
        (TeamSalesFilters { sort: SalesSort::Oldest, ..Default::default() }, vec![100, 300, 200]),
        (TeamSalesFilters { sort: SalesSort::HighestAmount, ..Default::default() }, vec![300, 200, 100]),
        (TeamSalesFilters { sort: SalesSort::LowestAmount, ..Default::default() }, vec![100, 200, 300]),
        (TeamSalesFilters { from: december, ..Default::default() }, vec![200, 300]),
        (TeamSalesFilters { to: december, ..Default::default() }, vec![100]),
        (TeamSalesFilters { from: december, to: december_10, ..Default::default() }, vec![300]),
        (TeamSalesFilters { from: december_10, to: "2026-12-11T00:00:00Z".parse().ok(), ..Default::default() }, vec![]),
    ] {
        let page = fetch_sales_for_team(&db, &lead, ORGANIZATION, TEAM, &filters, 15, 0).await.unwrap();
        assert_eq!(page.team_name, "Team", "{filters:?}");
        let amounts: Vec<_> = page.sales.iter().map(|sale| sale.amount).collect();
        assert_eq!(amounts, expected, "{filters:?}");
        assert_eq!((page.total, page.total_amount), (expected.len() as i64, expected.iter().sum()), "{filters:?}");
    }

    // The second page of one: the totals still cover every page.
    let all = TeamSalesFilters::default();
    let page = fetch_sales_for_team(&db, &lead, ORGANIZATION, TEAM, &all, 1, 1).await.unwrap();
    assert_eq!((page.sales.len(), page.sales[0].amount, page.total, page.total_amount), (1, 300, 3, 600));

    // The seller leaves the team, changes their name, and then deletes their account: their sales stay in the list.
    // Deletes one row of "teamMember", then renames one user. Returns nothing.
    sqlx::query!(r#"DELETE FROM "teamMember" WHERE "userId" = 'seller'"#).execute(&db).await.unwrap();
    sqlx::query!(r#"UPDATE "user" SET "name" = 'New name' WHERE "id" = 'seller'"#).execute(&db).await.unwrap();
    let page = fetch_sales_for_team(&db, &lead, ORGANIZATION, TEAM, &all, 1, 0).await.unwrap();
    assert_eq!((page.sales[0].seller_id.as_ref(), page.sales[0].seller_name.as_str()), (Some(&seller), "New name"));
    // Clears the seller of their sales, which the foreign key does when an account is deleted. Returns nothing.
    sqlx::query!(r#"UPDATE "sale" SET "userId" = NULL WHERE "userId" = 'seller'"#).execute(&db).await.unwrap();
    let page = fetch_sales_for_team(&db, &lead, ORGANIZATION, TEAM, &all, 1, 0).await.unwrap();
    assert_eq!((page.sales[0].seller_id.as_ref(), page.sales[0].seller_name.as_str()), (None, "seller"));
    assert_eq!(page.total, 3);

    // The same period limit as a member's sales.
    let too_long = TeamSalesFilters { from: december, to: "2027-12-03T00:00:00Z".parse().ok(), ..Default::default() };
    let refused = fetch_sales_for_team(&db, &lead, ORGANIZATION, TEAM, &too_long, 15, 0).await;
    assert!(matches!(refused, Err(SaleError::PeriodTooLong)), "{refused:?}");
    let backwards = TeamSalesFilters { from: december_10, to: december, ..Default::default() };
    let refused = fetch_sales_for_team(&db, &lead, ORGANIZATION, TEAM, &backwards, 15, 0).await;
    assert!(matches!(refused, Err(SaleError::InvalidPeriod)), "{refused:?}");
}

#[tokio::test]
async fn teams_sales_are_for_its_lead_and_view_member_sales() {
    let db = sales_test_pool().await;
    let all = TeamSalesFilters::default();
    let (lead, seller, loner) = (UserId("lead".into()), UserId("seller".into()), UserId("loner".into()));

    // canViewSales on the team page always says the same as the list itself.
    fetch_sales_for_team(&db, &lead, ORGANIZATION, TEAM, &all, 15, 0).await.unwrap();
    assert!(fetch_team(&db, &lead, ORGANIZATION, TEAM).await.unwrap().can_view_sales);
    let refused = fetch_sales_for_team(&db, &seller, ORGANIZATION, TEAM, &all, 15, 0).await;
    assert!(matches!(refused, Err(SaleError::Organization(OrganizationError::InsufficientRole))), "{refused:?}");
    assert!(!fetch_team(&db, &seller, ORGANIZATION, TEAM).await.unwrap().can_view_sales);

    let refused = fetch_sales_for_team(&db, &UserId("outsider".into()), ORGANIZATION, TEAM, &all, 15, 0).await;
    assert!(matches!(refused, Err(SaleError::Organization(OrganizationError::NotAMember))), "{refused:?}");

    // Gives the members' role the view_member_sales permission. Adds one row to the temporary table, returns nothing.
    sqlx::query!(
        r#"
        INSERT INTO "organizationRolePermission" ("roleId", "permission")
        SELECT "id", 'view_member_sales' FROM "organizationRole"
        "#
    )
    .execute(&db)
    .await
    .unwrap();
    fetch_sales_for_team(&db, &seller, ORGANIZATION, TEAM, &all, 15, 0).await.unwrap();
    assert!(fetch_team(&db, &seller, ORGANIZATION, TEAM).await.unwrap().can_view_sales);
    // A team the caller can't see looks like a missing one, even with view_member_sales.
    let refused = fetch_sales_for_team(&db, &loner, ORGANIZATION, TEAM, &all, 15, 0).await;
    assert!(matches!(refused, Err(SaleError::Team(TeamError::NotFound))), "{refused:?}");

    // Makes the role the owner role and takes its permissions away: the owner needs no permission row.
    // Changes one row, then deletes one row. Returns nothing.
    sqlx::query!(r#"UPDATE "organizationRole" SET "isOwner" = true, "isDefault" = false"#).execute(&db).await.unwrap();
    sqlx::query!(r#"DELETE FROM "organizationRolePermission""#).execute(&db).await.unwrap();
    fetch_sales_for_team(&db, &loner, ORGANIZATION, TEAM, &all, 15, 0).await.unwrap();
    assert!(fetch_team(&db, &loner, ORGANIZATION, TEAM).await.unwrap().can_view_sales);
    let refused = fetch_sales_for_team(&db, &loner, ORGANIZATION, ORGANIZATION, &all, 15, 0).await;
    assert!(matches!(refused, Err(SaleError::Team(TeamError::NotFound))), "{refused:?}");
}

#[tokio::test]
async fn organizations_sales_are_listed_filtered_and_sorted_with_the_permission() {
    let db = sales_test_pool().await;
    let (lead, seller, loner) = (UserId("lead".into()), UserId("seller".into()), UserId("loner".into()));
    let all = OrganizationSalesFilters::default();

    for (caller, team, amount) in [(&seller, Some(TEAM), 100), (&lead, Some(OTHER_TEAM), 300), (&loner, None, 200)] {
        record_sale(&db, caller, ORGANIZATION, team, amount, &HashMap::new()).await.unwrap();
    }
    // Moves the sales of 100, 300 and 200 to November 30th, December 5th and December 20th. Returns nothing.
    sqlx::query!(
        r#"
        UPDATE "sale"
        SET "createdAt" = CASE "amount"
            WHEN 100 THEN '2026-11-30T12:00:00Z'::timestamptz
            WHEN 300 THEN '2026-12-05T12:00:00Z'::timestamptz
            ELSE '2026-12-20T12:00:00Z'::timestamptz
        END
        "#
    )
    .execute(&db)
    .await
    .unwrap();
    // Adds a sale of another organization, which must never show up. Returns nothing.
    sqlx::query!(
        r#"INSERT INTO "sale" ("id", "organizationId", "name", "amount") VALUES ($1, $1, 'Other', 999)"#,
        Uuid::from_u128(99)
    )
    .execute(&db)
    .await
    .unwrap();

    // Leading a team is not enough to see everyone's sales.
    let refused = fetch_sales_for_organization(&db, &lead, ORGANIZATION, &all, 15, 0).await;
    assert!(matches!(refused, Err(SaleError::Organization(OrganizationError::InsufficientRole))), "{refused:?}");
    let refused = fetch_sales_for_organization(&db, &UserId("outsider".into()), ORGANIZATION, &all, 15, 0).await;
    assert!(matches!(refused, Err(SaleError::Organization(OrganizationError::NotAMember))), "{refused:?}");

    // Gives the members' role the view_member_sales permission. Adds one row to the temporary table, returns nothing.
    sqlx::query!(
        r#"
        INSERT INTO "organizationRolePermission" ("roleId", "permission")
        SELECT "id", 'view_member_sales' FROM "organizationRole"
        "#
    )
    .execute(&db)
    .await
    .unwrap();

    let (december, december_10) = ("2026-12-01T00:00:00Z".parse().ok(), "2026-12-10T00:00:00Z".parse().ok());
    for (filters, expected) in [
        (OrganizationSalesFilters::default(), vec![200, 300, 100]),
        (OrganizationSalesFilters { sort: SalesSort::Oldest, ..Default::default() }, vec![100, 300, 200]),
        (OrganizationSalesFilters { sort: SalesSort::HighestAmount, ..Default::default() }, vec![300, 200, 100]),
        (OrganizationSalesFilters { sort: SalesSort::LowestAmount, ..Default::default() }, vec![100, 200, 300]),
        (OrganizationSalesFilters { from: december, ..Default::default() }, vec![200, 300]),
        (OrganizationSalesFilters { to: december, ..Default::default() }, vec![100]),
        (OrganizationSalesFilters { from: december, to: december_10, ..Default::default() }, vec![300]),
        (OrganizationSalesFilters { team_id: Some(TEAM), ..Default::default() }, vec![100]),
        (OrganizationSalesFilters { team_id: Some(TEAM), from: december, ..Default::default() }, vec![]),
    ] {
        let page = fetch_sales_for_organization(&db, &loner, ORGANIZATION, &filters, 15, 0).await.unwrap();
        let amounts: Vec<_> = page.sales.iter().map(|sale| sale.amount).collect();
        assert_eq!(amounts, expected, "{filters:?}");
        assert_eq!((page.total, page.total_amount), (expected.len() as i64, expected.iter().sum()), "{filters:?}");
        // The same whatever the filters are.
        let teams: Vec<_> = page.teams.iter().map(|team| team.name.as_str()).collect();
        assert_eq!((page.organization_name.as_str(), teams), ("Test", vec!["Other", "Team"]), "{filters:?}");
    }

    // The second page of one: the totals still cover every page.
    let page = fetch_sales_for_organization(&db, &loner, ORGANIZATION, &all, 1, 1).await.unwrap();
    assert_eq!((page.sales.len(), page.sales[0].amount, page.total, page.total_amount), (1, 300, 3, 600));

    // Clears the seller and the team of one sale, which the foreign keys do when they are deleted. Returns nothing.
    sqlx::query!(r#"UPDATE "sale" SET "userId" = NULL, "teamId" = NULL WHERE "amount" = 100"#).execute(&db).await.unwrap();
    let page = fetch_sales_for_organization(&db, &loner, ORGANIZATION, &all, 15, 0).await.unwrap();
    let (kept, cleared) = (&page.sales[1], &page.sales[2]);
    assert_eq!((kept.seller_id.as_ref(), kept.team_id, kept.team_name.as_deref()), (Some(&lead), Some(OTHER_TEAM), Some("Other")));
    assert_eq!((cleared.seller_id.as_ref(), cleared.seller_name.as_str(), cleared.team_id), (None, "seller", None));

    // The same period limit as the other lists.
    let too_long = OrganizationSalesFilters { from: december, to: "2027-12-03T00:00:00Z".parse().ok(), ..Default::default() };
    let refused = fetch_sales_for_organization(&db, &loner, ORGANIZATION, &too_long, 15, 0).await;
    assert!(matches!(refused, Err(SaleError::PeriodTooLong)), "{refused:?}");

    // Makes the role the owner role and takes its permissions away: the owner needs no permission row.
    // Changes one row, then deletes one row. Returns nothing.
    sqlx::query!(r#"UPDATE "organizationRole" SET "isOwner" = true, "isDefault" = false"#).execute(&db).await.unwrap();
    sqlx::query!(r#"DELETE FROM "organizationRolePermission""#).execute(&db).await.unwrap();
    assert_eq!(fetch_sales_for_organization(&db, &loner, ORGANIZATION, &all, 15, 0).await.unwrap().total, 3);
}

#[test]
fn organization_sales_query_string_is_read_like_the_app_sends_it() {
    let query: FetchSalesForOrganizationQuery = serde_json::from_value(json!({ "page": 1 })).unwrap();
    assert!(query.from.is_none() && query.team_id.is_none() && matches!(query.sort, SalesSort::Newest));
    let query: FetchSalesForOrganizationQuery =
        serde_json::from_value(json!({ "page": 1, "teamId": TEAM, "sort": "highest_amount" })).unwrap();
    assert!(query.team_id == Some(TEAM) && matches!(query.sort, SalesSort::HighestAmount));
}

#[test]
fn team_sales_query_string_only_needs_the_page() {
    let query: FetchSalesForTeamQuery = serde_json::from_value(json!({ "page": 1 })).unwrap();
    assert!(query.from.is_none() && query.to.is_none() && matches!(query.sort, SalesSort::Newest));
}

#[tokio::test]
async fn sale_is_deleted_by_its_seller_or_with_the_permission() {
    let db = sales_test_pool().await;
    let queue = BackgroundQueue::new(tokio::sync::mpsc::channel(1).0);
    let (lead, seller, outsider) = (UserId("lead".into()), UserId("seller".into()), UserId("outsider".into()));
    for (caller, amount) in [(&seller, 100), (&seller, 200), (&lead, 300)] {
        record_sale(&db, caller, ORGANIZATION, Some(TEAM), amount, &HashMap::new()).await.unwrap();
    }
    // Reads the ids of the three sales, the smallest amount first. Changes nothing.
    let ids = sqlx::query_scalar!(r#"SELECT "id" FROM "sale" ORDER BY "amount""#).fetch_all(&db).await.unwrap();

    // What each list says about deleting, as (amount, canDelete), the smallest amount first.
    let (team_sort, member_sort) = (
        TeamSalesFilters { sort: SalesSort::LowestAmount, ..Default::default() },
        MemberSalesFilters { sort: SalesSort::LowestAmount, ..Default::default() },
    );
    let team_flags = async || -> Vec<(i64, bool)> {
        let page = fetch_sales_for_team(&db, &lead, ORGANIZATION, TEAM, &team_sort, 15, 0).await.unwrap();
        page.sales.iter().map(|sale| (sale.amount, sale.can_delete)).collect()
    };
    let own = fetch_sales_for_member(&db, &seller, ORGANIZATION, &seller, &member_sort, 15, 0).await.unwrap();
    assert!(own.sales.iter().all(|sale| sale.can_delete));
    // Leading the team is enough to see its sales, but not to delete them.
    assert_eq!(team_flags().await, [(100, false), (200, false), (300, true)]);

    let refused = delete_sale(&db, queue.clone(), &lead, ORGANIZATION, ids[0]).await;
    assert!(matches!(refused, Err(SaleError::Organization(OrganizationError::InsufficientRole))), "{refused:?}");
    let refused = delete_sale(&db, queue.clone(), &outsider, ORGANIZATION, ids[0]).await;
    assert!(matches!(refused, Err(SaleError::Organization(OrganizationError::NotAMember))), "{refused:?}");
    assert_eq!(sale_count(&db).await, 3);

    // The seller deletes their own, once. The sum and the count follow right away.
    delete_sale(&db, queue.clone(), &seller, ORGANIZATION, ids[0]).await.unwrap();
    let refused = delete_sale(&db, queue.clone(), &seller, ORGANIZATION, ids[0]).await;
    assert!(matches!(refused, Err(SaleError::SaleNotFound)), "{refused:?}");
    let page = fetch_sales_for_team(&db, &lead, ORGANIZATION, TEAM, &team_sort, 15, 0).await.unwrap();
    assert_eq!((page.total, page.total_amount), (2, 500));

    // The seller deleted their account: the sale is nobody's own anymore. Changes one row. Returns nothing.
    sqlx::query!(r#"UPDATE "sale" SET "userId" = NULL WHERE "userId" = 'seller'"#).execute(&db).await.unwrap();
    assert_eq!(team_flags().await, [(200, false), (300, true)]);

    // Gives the members' role both sales permissions. Adds two rows to the temporary table, returns nothing.
    sqlx::query!(
        r#"
        INSERT INTO "organizationRolePermission" ("roleId", "permission")
        SELECT "id", UNNEST(ARRAY['view_member_sales', 'delete_member_sales']::"organizationPermission"[])
        FROM "organizationRole"
        "#
    )
    .execute(&db)
    .await
    .unwrap();
    assert_eq!(team_flags().await, [(200, true), (300, true)]);
    let page = fetch_sales_for_organization(&db, &seller, ORGANIZATION, &Default::default(), 15, 0).await.unwrap();
    assert!(page.sales.len() == 2 && page.sales.iter().all(|sale| sale.can_delete));
    delete_sale(&db, queue.clone(), &lead, ORGANIZATION, ids[1]).await.unwrap();

    // Makes the role the owner role and takes its permissions away: the owner needs no permission row.
    // Changes one row, then deletes two rows. Returns nothing.
    sqlx::query!(r#"UPDATE "organizationRole" SET "isOwner" = true, "isDefault" = false"#).execute(&db).await.unwrap();
    sqlx::query!(r#"DELETE FROM "organizationRolePermission""#).execute(&db).await.unwrap();
    // A sale of another organization can't be deleted through this one, even by the owner. Adds one row, returns nothing.
    let other = Uuid::from_u128(99);
    sqlx::query!(r#"INSERT INTO "sale" ("id", "organizationId", "name", "amount") VALUES ($1, $1, 'Other', 1)"#, other)
        .execute(&db)
        .await
        .unwrap();
    let refused = delete_sale(&db, queue.clone(), &seller, ORGANIZATION, other).await;
    assert!(matches!(refused, Err(SaleError::SaleNotFound)), "{refused:?}");
    delete_sale(&db, queue, &seller, ORGANIZATION, ids[2]).await.unwrap();
    assert_eq!(sale_count(&db).await, 1);
}

#[tokio::test]
async fn sales_lists_compare_with_an_earlier_period() {
    let db = sales_test_pool().await;
    let seller = UserId("seller".into());
    let_members_view_sales(&db).await;
    // It is December 26th, 10:15 in Belgrade (09:15 in UTC). Adds sales of yesterday (at 09:00, one second before 10:15,
    // at 10:15 and at 11:00), one of today, and one of another organization. Returns nothing.
    sqlx::query!(
        r#"
        INSERT INTO "sale" ("id", "organizationId", "userId", "name", "teamId", "amount", "createdAt")
        SELECT gen_random_uuid(), "organizationId", "userId", 'x', "teamId", "amount", "createdAt"
        FROM (VALUES
            ($1::uuid, 'seller', $2::uuid, 1, '2026-12-25T08:00:00Z'::timestamptz),
            ($1, 'lead', $3, 10, '2026-12-25T09:14:59Z'),
            ($1, 'seller', $2, 100, '2026-12-25T09:15:00Z'),
            ($1, 'seller', $2, 1000, '2026-12-25T10:00:00Z'),
            ($1, 'seller', $2, 10000, '2026-12-26T08:00:00Z'),
            ($4, 'seller', NULL, 100000, '2026-12-25T08:00:00Z')
        ) AS "newSale" ("organizationId", "userId", "teamId", "amount", "createdAt")
        "#,
        ORGANIZATION,
        TEAM,
        OTHER_TEAM,
        Uuid::from_u128(99)
    )
    .execute(&db)
    .await
    .unwrap();
    let time = |time: &str| time.parse().ok();
    let (from, to) = (time("2026-12-25T23:00:00Z"), time("2026-12-26T23:00:00Z"));
    let (previous_from, previous_to) = (time("2026-12-24T23:00:00Z"), time("2026-12-25T09:15:00Z"));

    // Everyone's, one team's, and one member's: only the sales before 10:15, and the list itself doesn't change.
    for (team_id, expected) in [(None, (2, 11)), (Some(TEAM), (1, 1)), (Some(OTHER_TEAM), (1, 10)), (Some(ORGANIZATION), (0, 0))] {
        let filters = OrganizationSalesFilters { from, to, previous_from, previous_to, team_id, ..Default::default() };
        let page = fetch_sales_for_organization(&db, &seller, ORGANIZATION, &filters, 15, 0).await.unwrap();
        let expected = SalesTotals { total: expected.0, total_amount: expected.1 };
        assert_eq!(page.previous_totals, Some(expected), "{filters:?}");
        let today = if team_id.is_none() || team_id == Some(TEAM) { (1, 10000) } else { (0, 0) };
        assert_eq!((page.total, page.total_amount), today, "{filters:?}");
    }
    let filters = TeamSalesFilters { from, to, previous_from, previous_to, ..Default::default() };
    let page = fetch_sales_for_team(&db, &seller, ORGANIZATION, TEAM, &filters, 15, 0).await.unwrap();
    assert_eq!((page.total, page.previous_totals), (1, Some(SalesTotals { total: 1, total_amount: 1 })));
    for (team_id, expected) in [(None, (1, 1)), (Some(OTHER_TEAM), (0, 0))] {
        let filters = MemberSalesFilters { from, to, previous_from, previous_to, team_id, ..Default::default() };
        let page = fetch_sales_for_member(&db, &seller, ORGANIZATION, &seller, &filters, 15, 0).await.unwrap();
        let expected = SalesTotals { total: expected.0, total_amount: expected.1 };
        assert_eq!(page.previous_totals, Some(expected), "{filters:?}");
    }

    // Nothing sent: nothing to compare with.
    let page = fetch_sales_for_organization(&db, &seller, ORGANIZATION, &Default::default(), 15, 0).await.unwrap();
    assert_eq!((page.total, page.previous_totals), (5, None));
    let page = fetch_sales_for_team(&db, &seller, ORGANIZATION, TEAM, &Default::default(), 15, 0).await.unwrap();
    assert_eq!(page.previous_totals, None);
    let page = fetch_sales_for_member(&db, &seller, ORGANIZATION, &seller, &Default::default(), 15, 0).await.unwrap();
    assert_eq!(page.previous_totals, None);

    // One end missing, the wrong way around, and too long: the error names the field that is wrong.
    for (previous_from, previous_to, expected) in [
        (None, previous_to, "previousFrom"),
        (previous_from, None, "previousTo"),
        (previous_to, previous_from, "previousTo"),
        (time("2025-01-01T00:00:00Z"), previous_to, "previousTo"),
    ] {
        let refusals = [
            fetch_sales_for_organization(
                &db,
                &seller,
                ORGANIZATION,
                &OrganizationSalesFilters { previous_from, previous_to, ..Default::default() },
                15,
                0,
            )
            .await
            .unwrap_err(),
            fetch_sales_for_team(
                &db,
                &seller,
                ORGANIZATION,
                TEAM,
                &TeamSalesFilters { previous_from, previous_to, ..Default::default() },
                15,
                0,
            )
            .await
            .unwrap_err(),
            fetch_sales_for_member(
                &db,
                &seller,
                ORGANIZATION,
                &seller,
                &MemberSalesFilters { previous_from, previous_to, ..Default::default() },
                15,
                0,
            )
            .await
            .unwrap_err(),
        ];
        for refused in refusals {
            let AppError::Validation(errors) = AppError::from(refused) else { panic!("not a validation error") };
            let fields: Vec<_> = errors.into_iter().map(|error| error.field).collect();
            assert_eq!(fields, [expected]);
        }
    }

    // The names the app sends.
    let query = "page=1&previousFrom=2026-12-24T23:00:00Z&previousTo=2026-12-25T09:15:00Z";
    let uri = format!("http://localhost/?{query}").parse().unwrap();
    let query = axum::extract::Query::<FetchSalesForOrganizationQuery>::try_from_uri(&uri).unwrap();
    assert_eq!((query.previous_from, query.previous_to), (previous_from, previous_to));
}

#[tokio::test]
async fn daily_totals_are_added_up_per_day_in_the_users_time_zone() {
    let db = sales_test_pool().await;
    let seller = UserId("seller".into());
    let_members_view_sales(&db).await;
    // Adds sales around midnight in Belgrade (23:00 in UTC in winter), one on each edge of the period (`to` is not part
    // of it), and one of another organization. Returns nothing.
    sqlx::query!(
        r#"
        INSERT INTO "sale" ("id", "organizationId", "userId", "name", "amount", "createdAt")
        SELECT gen_random_uuid(), "organizationId", "userId", 'x', "amount", "createdAt"
        FROM (VALUES
            ($1::uuid, 'seller', 1, '2026-12-19T22:59:59Z'::timestamptz),
            ($1, 'seller', 10, '2026-12-19T23:00:00Z'),
            ($1, 'seller', 100, '2026-12-23T22:30:00Z'),
            ($1, 'seller', 1000, '2026-12-23T23:30:00Z'),
            ($1, 'lead', 10000, '2026-12-24T12:00:00Z'),
            ($1, 'seller', 100000, '2026-12-25T23:00:00Z'),
            ($2, 'seller', 1000000, '2026-12-24T12:00:00Z')
        ) AS "newSale" ("organizationId", "userId", "amount", "createdAt")
        "#,
        ORGANIZATION,
        Uuid::from_u128(99)
    )
    .execute(&db)
    .await
    .unwrap();

    for (time_zone, user_id, expected) in [
        (
            "Europe/Belgrade",
            None,
            json!([
                { "day": "2026-12-20", "total": 1, "totalAmount": 10 },
                { "day": "2026-12-23", "total": 1, "totalAmount": 100 },
                { "day": "2026-12-24", "total": 2, "totalAmount": 11000 },
            ]),
        ),
        (
            "Europe/Belgrade",
            Some(&seller),
            json!([
                { "day": "2026-12-20", "total": 1, "totalAmount": 10 },
                { "day": "2026-12-23", "total": 1, "totalAmount": 100 },
                { "day": "2026-12-24", "total": 1, "totalAmount": 1000 },
            ]),
        ),
        (
            "UTC",
            None,
            json!([
                { "day": "2026-12-19", "total": 1, "totalAmount": 10 },
                { "day": "2026-12-23", "total": 2, "totalAmount": 1100 },
                { "day": "2026-12-24", "total": 1, "totalAmount": 10000 },
            ]),
        ),
    ] {
        let filters = daily_filters("2026-12-19T23:00:00Z", "2026-12-25T23:00:00Z", time_zone, user_id);
        let days = fetch_daily_sales_totals(&db, &seller, ORGANIZATION, &filters).await.unwrap();
        assert_eq!(serde_json::to_value(&days).unwrap(), expected, "{filters:?}");
    }

    let empty = daily_filters("2026-01-01T00:00:00Z", "2026-02-01T00:00:00Z", "Europe/Belgrade", None);
    assert_eq!(fetch_daily_sales_totals(&db, &seller, ORGANIZATION, &empty).await.unwrap(), []);

    // An unknown name is refused, also when there are no sales to add up.
    for time_zone in ["Europe/Nowhere", "", "UTC'"] {
        let filters = daily_filters("2026-01-01T00:00:00Z", "2026-02-01T00:00:00Z", time_zone, None);
        let refused = fetch_daily_sales_totals(&db, &seller, ORGANIZATION, &filters).await;
        assert!(matches!(refused, Err(SaleError::InvalidTimeZone)), "{time_zone}: {refused:?}");
    }
    // If only Postgres doesn't know the name, it answers with this code, which fetch_daily_sales_totals also turns into
    // InvalidTimeZone. Reads nothing from any table.
    let error = sqlx::query_scalar!("SELECT now() AT TIME ZONE $1::text", "Europe/Nowhere").fetch_one(&db).await.unwrap_err();
    assert_eq!(error.as_database_error().unwrap().code().as_deref(), Some("22023"));

    // The same period rules as the lists.
    let too_long = daily_filters("2026-01-01T00:00:00Z", "2027-01-04T00:00:00Z", "UTC", None);
    let refused = fetch_daily_sales_totals(&db, &seller, ORGANIZATION, &too_long).await;
    assert!(matches!(refused, Err(SaleError::PeriodTooLong)), "{refused:?}");
    let backwards = daily_filters("2026-02-01T00:00:00Z", "2026-01-01T00:00:00Z", "UTC", None);
    let refused = fetch_daily_sales_totals(&db, &seller, ORGANIZATION, &backwards).await;
    assert!(matches!(refused, Err(SaleError::InvalidPeriod)), "{refused:?}");
}

#[tokio::test]
async fn daily_totals_need_the_permission_for_more_than_your_own_sales() {
    let db = sales_test_pool().await;
    let (seller, lead, outsider) = (UserId("seller".into()), UserId("lead".into()), UserId("outsider".into()));
    let filters = |user_id| daily_filters("2026-12-01T00:00:00Z", "2026-12-31T00:00:00Z", "UTC", user_id);

    fetch_daily_sales_totals(&db, &seller, ORGANIZATION, &filters(Some(&seller))).await.unwrap();
    for user_id in [None, Some(&lead), Some(&outsider)] {
        let refused = fetch_daily_sales_totals(&db, &seller, ORGANIZATION, &filters(user_id)).await;
        assert!(matches!(refused, Err(SaleError::Organization(OrganizationError::InsufficientRole))), "{refused:?}");
    }
    let refused = fetch_daily_sales_totals(&db, &outsider, ORGANIZATION, &filters(Some(&outsider))).await;
    assert!(matches!(refused, Err(SaleError::Organization(OrganizationError::NotAMember))), "{refused:?}");

    let_members_view_sales(&db).await;
    for user_id in [None, Some(&lead)] {
        fetch_daily_sales_totals(&db, &seller, ORGANIZATION, &filters(user_id)).await.unwrap();
    }
    let refused = fetch_daily_sales_totals(&db, &seller, ORGANIZATION, &filters(Some(&outsider))).await;
    assert!(matches!(refused, Err(SaleError::Organization(OrganizationError::MemberNotFound))), "{refused:?}");
}

#[test]
fn daily_totals_query_string_is_read_like_the_app_sends_it() {
    let read = |query: &str| {
        let uri = format!("http://localhost/?{query}").parse().unwrap();
        axum::extract::Query::<DailySalesTotalsFilters>::try_from_uri(&uri).map(|query| query.0)
    };
    // The "/" of the time zone may be sent as it is or encoded.
    for time_zone in ["Europe/Belgrade", "Europe%2FBelgrade"] {
        let period = "from=2026-11-25T23:00:00Z&to=2026-12-25T23:00:00.000Z";
        let filters = read(&format!("{period}&timeZone={time_zone}&userId=seller")).unwrap();
        assert_eq!((filters.time_zone.as_str(), filters.user_id), ("Europe/Belgrade", Some(UserId("seller".into()))));
        assert!(read(&format!("{period}&timeZone={time_zone}")).unwrap().user_id.is_none());
        assert!(read(period).is_err());
    }
}

fn daily_filters(from: &str, to: &str, time_zone: &str, user_id: Option<&UserId>) -> DailySalesTotalsFilters {
    DailySalesTotalsFilters {
        from: from.parse().unwrap(),
        to: to.parse().unwrap(),
        time_zone: time_zone.into(),
        user_id: user_id.cloned(),
    }
}

async fn let_members_view_sales(db: &PgPool) {
    // Gives the members' role the view_member_sales permission. Adds one row to the temporary table, returns nothing.
    sqlx::query!(
        r#"
        INSERT INTO "organizationRolePermission" ("roleId", "permission")
        SELECT "id", 'view_member_sales' FROM "organizationRole"
        "#
    )
    .execute(db)
    .await
    .unwrap();
}

#[test]
fn sales_permissions_have_the_json_names_the_app_uses() {
    assert_eq!(serde_json::to_string(&OrganizationPermission::DeleteMemberSales).unwrap(), r#""delete_member_sales""#);
    assert_eq!(serde_json::to_string(&OrganizationPermission::ViewMemberSales).unwrap(), r#""view_member_sales""#);
}

#[tokio::test]
async fn organization_is_created_with_the_picked_currency_and_time_zone() {
    let db = sales_test_pool().await;
    let outsider = UserId("outsider".into());

    create_organization(&db, outsider.clone(), "Euro shop with a name that is longer than 50 letters".into(), OrganizationCurrency::Eur, chrono_tz::Europe::Paris, false)
        .await
        .unwrap();

    let organizations = fetch_my_sale_organizations(&db, &outsider, false).await.unwrap();
    assert_eq!(organizations.len(), 1);
    let organization = fetch_organization(&db, &outsider, organizations[0].id).await.unwrap();
    assert_eq!(organization.currency, OrganizationCurrency::Eur);
    assert_eq!(organization.time_zone, "Europe/Paris");

    // Reads the new organization's leaderboards from the temporary table. Changes nothing.
    // It has one, without a team, and its name is cut to the 50 characters a leaderboard's name can have.
    let leaderboards = sqlx::query!(
        r#"SELECT "teamId" AS "team_id", "name" FROM "leaderboard" WHERE "organizationId" = $1"#,
        organization.id
    )
    .fetch_all(&db)
    .await
    .unwrap();
    assert_eq!(leaderboards.len(), 1);
    assert_eq!(leaderboards[0].team_id, None);
    assert_eq!(leaderboards[0].name, "Euro shop with a name that is longer than 50 lette");
}

#[test]
fn time_zone_is_optional_but_must_exist() {
    let request: CreateOrganizationRequest = serde_json::from_value(json!({ "name": "Shop" })).unwrap();
    assert_eq!(request.time_zone, None);
    let request: CreateOrganizationRequest =
        serde_json::from_value(json!({ "name": "Shop", "timeZone": "America/Argentina/Buenos_Aires" })).unwrap();
    assert_eq!(request.time_zone, Some(chrono_tz::America::Argentina::Buenos_Aires));
    for wrong in ["Europe/Nowhere", "+01:00", ""] {
        let request = serde_json::from_value::<CreateOrganizationRequest>(json!({ "name": "Shop", "timeZone": wrong }));
        assert!(request.is_err(), "{wrong}");
    }
}

#[tokio::test]
async fn rust_and_the_database_have_the_same_default_time_zone() {
    let db = sales_test_pool().await;

    // Reads the default of "organization"."timeZone" in the real table. Changes nothing.
    // Returns it as SQL text: 'America/New_York'::text.
    let database_default = sqlx::query_scalar!(
        r#"
        SELECT column_default AS "column_default!"
        FROM information_schema.columns
        WHERE table_schema = 'public' AND table_name = 'organization' AND column_name = 'timeZone'
        "#
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(database_default, format!("'{}'::text", DEFAULT_TIME_ZONE.name()));
}

#[test]
fn currency_is_usd_when_it_is_not_sent() {
    let request: CreateOrganizationRequest = serde_json::from_value(json!({ "name": "Shop" })).unwrap();
    assert_eq!(request.currency, OrganizationCurrency::Usd);
    let request: CreateOrganizationRequest =
        serde_json::from_value(json!({ "name": "Shop", "currency": "EUR" })).unwrap();
    assert_eq!(request.currency, OrganizationCurrency::Eur);
    assert!(serde_json::from_value::<CreateOrganizationRequest>(json!({ "name": "Shop", "currency": "GBP" })).is_err());
}

#[tokio::test]
async fn sale_fields_can_be_added_changed_reordered_and_deleted() {
    let db = sales_test_pool().await;
    let (lead, seller) = (UserId("lead".into()), UserId("seller".into()));
    let queue = BackgroundQueue::new(tokio::sync::mpsc::channel(1).0);
    let names = async || -> Vec<String> {
        fetch_sale_fields(&db, &lead, ORGANIZATION).await.unwrap().into_iter().map(|field| field.name).collect()
    };

    // Nobody here is the owner, so without the permission every action is refused.
    let refused = fetch_sale_fields(&db, &seller, ORGANIZATION).await;
    assert!(matches!(refused, Err(SaleError::Organization(OrganizationError::InsufficientRole))), "{refused:?}");
    let refused = create_sale_field(&db, &seller, ORGANIZATION, "A".into(), SaleFieldType::Any, true).await;
    assert!(matches!(refused, Err(SaleError::Organization(OrganizationError::InsufficientRole))), "{refused:?}");
    let refused = update_sale_field(&db, &seller, ORGANIZATION, TEAM, None, None, Some(true)).await;
    assert!(matches!(refused, Err(SaleError::Organization(OrganizationError::InsufficientRole))), "{refused:?}");
    let refused = delete_sale_field(&db, queue.clone(), &seller, ORGANIZATION, TEAM).await;
    assert!(matches!(refused, Err(SaleError::Organization(OrganizationError::InsufficientRole))), "{refused:?}");
    let refused = reorder_sale_fields(&db, &seller, ORGANIZATION, &[]).await;
    assert!(matches!(refused, Err(SaleError::Organization(OrganizationError::InsufficientRole))), "{refused:?}");

    let_members_edit_the_organization(&db).await;
    let customer = create_sale_field(&db, &lead, ORGANIZATION, " Customer ".into(), SaleFieldType::Text, false).await.unwrap();
    let invoice = create_sale_field(&db, &lead, ORGANIZATION, "Invoice".into(), SaleFieldType::Number, true).await.unwrap();
    assert_eq!(names().await, ["Customer", "Invoice"]);

    // Names are unique ignoring upper/lowercase, and can't be blank.
    let refused = create_sale_field(&db, &lead, ORGANIZATION, "customer".into(), SaleFieldType::Any, true).await;
    assert!(matches!(refused, Err(SaleError::FieldNameTaken)), "{refused:?}");
    let refused = update_sale_field(&db, &lead, ORGANIZATION, invoice, Some("CUSTOMER".into()), None, None).await;
    assert!(matches!(refused, Err(SaleError::FieldNameTaken)), "{refused:?}");
    let refused = create_sale_field(&db, &lead, ORGANIZATION, "  ".into(), SaleFieldType::Any, true).await;
    assert!(matches!(refused, Err(SaleError::InvalidFieldName)), "{refused:?}");

    // Only what is sent changes.
    update_sale_field(&db, &lead, ORGANIZATION, invoice, None, Some(SaleFieldType::Any), None).await.unwrap();
    update_sale_field(&db, &lead, ORGANIZATION, invoice, Some("Bill".into()), None, None).await.unwrap();
    let fields = fetch_sale_fields(&db, &lead, ORGANIZATION).await.unwrap();
    assert_eq!((fields[1].name.as_str(), fields[1].field_type, fields[1].is_optional), ("Bill", SaleFieldType::Any, true));

    reorder_sale_fields(&db, &lead, ORGANIZATION, &[invoice, customer]).await.unwrap();
    assert_eq!(names().await, ["Bill", "Customer"]);
    // One missing, one twice, one unknown.
    for ids in [vec![invoice], vec![invoice, invoice], vec![invoice, TEAM]] {
        let refused = reorder_sale_fields(&db, &lead, ORGANIZATION, &ids).await;
        assert!(matches!(refused, Err(SaleError::FieldsChanged)), "{refused:?}");
    }
    assert_eq!(names().await, ["Bill", "Customer"]);

    delete_sale_field(&db, queue.clone(), &lead, ORGANIZATION, invoice).await.unwrap();
    let refused = delete_sale_field(&db, queue, &lead, ORGANIZATION, invoice).await;
    assert!(matches!(refused, Err(SaleError::FieldNotFound)), "{refused:?}");
    let refused = update_sale_field(&db, &lead, ORGANIZATION, invoice, None, None, Some(true)).await;
    assert!(matches!(refused, Err(SaleError::FieldNotFound)), "{refused:?}");

    // A new field goes last, and the 11th one is refused.
    for number in 2..=10 {
        create_sale_field(&db, &lead, ORGANIZATION, format!("Field {number}"), SaleFieldType::Any, true).await.unwrap();
    }
    assert_eq!(names().await.last().unwrap(), "Field 10");
    let refused = create_sale_field(&db, &lead, ORGANIZATION, "One more".into(), SaleFieldType::Any, true).await;
    assert!(matches!(refused, Err(SaleError::TooManyFields)), "{refused:?}");
}

#[tokio::test]
async fn sale_is_saved_with_the_answers_to_the_custom_fields() {
    let db = sales_test_pool().await;
    let seller = UserId("seller".into());
    let_members_edit_the_organization(&db).await;
    let customer = create_sale_field(&db, &seller, ORGANIZATION, "Customer".into(), SaleFieldType::Text, false).await.unwrap();
    let invoice = create_sale_field(&db, &seller, ORGANIZATION, "Invoice".into(), SaleFieldType::Number, true).await.unwrap();
    let note = create_sale_field(&db, &seller, ORGANIZATION, "Note".into(), SaleFieldType::Any, true).await.unwrap();

    // The "Record a Sale" page gets the fields in order, as JSON.
    let organizations = fetch_my_sale_organizations(&db, &seller, false).await.unwrap();
    assert_eq!(
        serde_json::to_value(&organizations).unwrap()[0]["fields"],
        json!([
            { "id": customer, "name": "Customer", "type": "text", "isOptional": false },
            { "id": invoice, "name": "Invoice", "type": "number", "isOptional": true },
            { "id": note, "name": "Note", "type": "any", "isOptional": true },
        ])
    );

    // (what was typed, the fields with a problem)
    let long = "a".repeat(101);
    let cases = [
        (vec![], vec![customer]),
        (vec![(customer, "  ")], vec![customer]),
        (vec![(customer, "Ana 2"), (invoice, "12a")], vec![customer, invoice]),
        (vec![(customer, "Ana"), (note, long.as_str())], vec![note]),
    ];
    for (typed, expected) in cases {
        let typed: HashMap<Uuid, String> = typed.into_iter().map(|(id, text)| (id, text.to_string())).collect();
        let refused = record_sale(&db, &seller, ORGANIZATION, Some(TEAM), 100, &typed).await;
        let Err(SaleError::InvalidFieldAnswers(problems)) = refused else { panic!("{typed:?}: {refused:?}") };
        let problem_fields: Vec<_> = problems.into_iter().map(|problem| problem.field).collect();
        let expected: Vec<_> = expected.iter().map(|id| format!("fields.{id}")).collect();
        assert_eq!(problem_fields, expected, "{typed:?}");
    }
    assert_eq!(sale_count(&db).await, 0);

    // Spaces are cut off, the blank "Note" is not saved, and an unknown field id is ignored.
    let typed = HashMap::from([(invoice, "0042".into()), (customer, " Ana ".into()), (note, "".into()), (TEAM, "x".into())]);
    record_sale(&db, &seller, ORGANIZATION, Some(TEAM), 100, &typed).await.unwrap();

    // Renaming and deleting fields does not change the sale.
    update_sale_field(&db, &seller, ORGANIZATION, customer, Some("Client".into()), None, None).await.unwrap();
    let queue = BackgroundQueue::new(tokio::sync::mpsc::channel(1).0);
    delete_sale_field(&db, queue, &seller, ORGANIZATION, invoice).await.unwrap();
    let page = fetch_sales_for_member(&db, &seller, ORGANIZATION, &seller, &MemberSalesFilters::default(), 15, 0).await.unwrap();
    assert_eq!(
        serde_json::to_value(&page.sales[0].fields).unwrap(),
        json!([{ "name": "Customer", "value": "Ana" }, { "name": "Invoice", "value": "0042" }])
    );
}

#[tokio::test]
async fn sales_routes_do_not_clash() {
    // axum panics while building the router if two routes overlap. The pool is lazy, so no database is contacted.
    let db = PgPool::connect_lazy("postgres://localhost/unused").unwrap();
    let _ = sales_routes(&test_state(db));
}

async fn let_members_edit_the_organization(db: &PgPool) {
    // Gives the members' role the edit_organization permission. Adds one row to the temporary table, returns nothing.
    sqlx::query!(
        r#"
        INSERT INTO "organizationRolePermission" ("roleId", "permission")
        SELECT "id", 'edit_organization' FROM "organizationRole"
        "#
    )
    .execute(db)
    .await
    .unwrap();
}

fn test_state(db: PgPool) -> AppState {
    let jobs = JobQueue::new(db.clone());
    AppState {
        db,
        jwks: JwksCache::new("http://127.0.0.1:1".into()),
        ratelimit_cache: Default::default(),
        background_queue: BackgroundQueue::new(tokio::sync::mpsc::channel(1).0),
        jobs,
        r2: None,
        resend: resend_rs::Resend::new("re_test"),
        resend_from_email: "test@example.test".into(),
        stripe: None,
        rust_api_secret: "test-rust-api-secret-at-least-32-chars".into(),
    }
}

async fn sale_count(db: &PgPool) -> i64 {
    // Counts the rows of the temporary sale table. Changes nothing.
    sqlx::query_scalar!(r#"SELECT COUNT(*) AS "count!" FROM "sale""#).fetch_one(db).await.unwrap()
}

/// One organization with "seller" (in "Team"), "loner" (in no team) and "lead" (in both teams).
/// "outsider" is in no organization.
async fn sales_test_pool() -> PgPool {
    dotenvy::dotenv().ok();
    let database_url = std::env::var("DATABASE_URL").unwrap();
    PgPoolOptions::new()
        .max_connections(1)
        .after_connect(|connection, _| {
            Box::pin(async move {
                // Creates empty temporary copies of the tables, which hide the real ones on this connection, and fills
                // them with the organization described above. Returns nothing.
                sqlx::raw_sql(
                    r#"
                    CREATE TEMP TABLE "user" (LIKE public."user" INCLUDING ALL);
                    CREATE TEMP TABLE "organization" (LIKE public."organization" INCLUDING ALL);
                    CREATE TEMP TABLE "organizationRole" (LIKE public."organizationRole" INCLUDING ALL);
                    CREATE TEMP TABLE "organizationRolePermission" (LIKE public."organizationRolePermission" INCLUDING ALL);
                    CREATE TEMP TABLE "organizationMember" (LIKE public."organizationMember" INCLUDING ALL);
                    CREATE TEMP TABLE "team" (LIKE public."team" INCLUDING ALL);
                    CREATE TEMP TABLE "teamMember" (LIKE public."teamMember" INCLUDING ALL);
                    CREATE TEMP TABLE "sale" (LIKE public."sale" INCLUDING ALL);
                    CREATE TEMP TABLE "saleField" (LIKE public."saleField" INCLUDING ALL);
                    CREATE TEMP TABLE "leaderboard" (LIKE public."leaderboard" INCLUDING ALL);
                    CREATE TEMP TABLE "leaderboardAward" (LIKE public."leaderboardAward" INCLUDING ALL);

                    -- LIKE gives copied indexes new names. SaleError finds FieldNameTaken by the real name, so this puts it back.
                    ALTER INDEX pg_temp."saleField_organizationId_lower_idx" RENAME TO "saleFieldNameKey";

                    INSERT INTO pg_temp."user" ("id", "name", "email", "emailVerified", "createdAt", "updatedAt")
                    SELECT id, id, id || '@example.test', true, now(), now()
                    FROM unnest(ARRAY['lead', 'seller', 'loner', 'outsider']) AS id;

                    INSERT INTO pg_temp."organization" ("id", "name", "slug")
                    VALUES ('00000000-0000-0000-0000-000000000001', 'Test', 'test');

                    INSERT INTO pg_temp."organizationRole" ("id", "organizationId", "name", "isDefault")
                    VALUES ('00000000-0000-0000-0000-000000000003', '00000000-0000-0000-0000-000000000001', 'Member', true);

                    INSERT INTO pg_temp."organizationMember" ("organizationId", "userId", "roleId")
                    SELECT '00000000-0000-0000-0000-000000000001', id, '00000000-0000-0000-0000-000000000003'
                    FROM unnest(ARRAY['lead', 'seller', 'loner']) AS id;

                    INSERT INTO pg_temp."team" ("id", "organizationId", "name", "leadId")
                    VALUES
                        ('00000000-0000-0000-0000-000000000004', '00000000-0000-0000-0000-000000000001', 'Team', 'lead'),
                        ('00000000-0000-0000-0000-000000000005', '00000000-0000-0000-0000-000000000001', 'Other', 'lead');

                    INSERT INTO pg_temp."teamMember" ("teamId", "organizationId", "userId")
                    VALUES
                        ('00000000-0000-0000-0000-000000000004', '00000000-0000-0000-0000-000000000001', 'lead'),
                        ('00000000-0000-0000-0000-000000000005', '00000000-0000-0000-0000-000000000001', 'lead'),
                        ('00000000-0000-0000-0000-000000000004', '00000000-0000-0000-0000-000000000001', 'seller');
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
