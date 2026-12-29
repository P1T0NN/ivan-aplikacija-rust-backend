// Creating, listing, updating and deleting teams, who may see them (view_all_teams), their members (list, add, remove, leave), transferring the lead, and the rules that protect the lead:
// a team lead can't leave the organization, be removed from it, or delete their account until the team has a new lead.
// Every table used here is a TEMP copy on the test's only connection, so the real tables are never read or changed.
use rust_starting_template::{
    features::{
        auth::auth_types::JwksCache,
        background_queue::background_queue_types::BackgroundQueue,
        jobs::jobs_types::JobQueue,
        emails::utils::hash_email_otp::hash_email_otp,
        organizations::{
            mutations::{leave_organization::leave_organization, remove_organization_member::remove_organization_member},
            organizations_errors::OrganizationError,
            organizations_types::OrganizationPermission,
            queries::fetch_organization_member::fetch_organization_member,
        },
        teams::{
            mutations::{
                add_team_member::add_team_member, create_team::create_team, delete_team::delete_team,
                leave_team::leave_team, remove_team_member::remove_team_member, update_team::update_team,
                transfer_team_lead::transfer_team_lead,
            },
            queries::{
                fetch_members_not_in_team::fetch_members_not_in_team, fetch_my_led_teams::fetch_my_led_teams,
                fetch_organization_teams::fetch_organization_teams, fetch_team::fetch_team,
                fetch_team_members::fetch_team_members,
            },
            teams_errors::TeamError,
            teams_routes::teams_routes,
        },
        translations::translations_types::Locale,
        user::{
            mutations::{
                delete_user_account::delete_user_account, request_account_deletion_code::request_account_deletion_code,
            },
            user_errors::UserError,
            user_types::UserId,
        },
    },
    state::AppState,
};
use sqlx::{PgPool, postgres::PgPoolOptions};
use uuid::Uuid;

const ORGANIZATION: Uuid = Uuid::from_u128(1);
const TEAM: Uuid = Uuid::from_u128(4);
const CODE: &str = "123456";

#[tokio::test]
async fn team_lead_can_leave_only_after_transferring_the_lead() {
    let db = team_test_pool().await;
    let lead = UserId("lead".into());

    let refused = leave_organization(&db, &lead, ORGANIZATION, false).await;
    assert!(matches!(refused, Err(OrganizationError::TeamLeadTransferRequired)), "{refused:?}");
    assert_eq!(member_count(&db).await, 3);

    make_member_the_lead(&db).await;
    leave_organization(&db, &lead, ORGANIZATION, false).await.unwrap();
    assert_eq!(member_count(&db).await, 2);
}

#[tokio::test]
async fn team_lead_can_be_removed_only_after_transferring_the_lead() {
    let db = team_test_pool().await;
    let (owner, lead) = (UserId("owner".into()), UserId("lead".into()));

    let refused = remove_organization_member(&db, &owner, ORGANIZATION, &lead).await;
    assert!(matches!(refused, Err(OrganizationError::TeamLeadTransferRequired)), "{refused:?}");
    assert_eq!(member_count(&db).await, 3);

    make_member_the_lead(&db).await;
    remove_organization_member(&db, &owner, ORGANIZATION, &lead).await.unwrap();
    assert_eq!(member_count(&db).await, 2);
}

#[tokio::test]
async fn leading_a_team_does_not_hide_the_remove_and_leave_buttons() {
    let db = team_test_pool().await;
    let (owner, lead) = (UserId("owner".into()), UserId("lead".into()));
    // Gives the default role (the one "lead" has) the view_members permission, so "lead" can open their own page.
    // Adds one row to the temporary table and returns nothing.
    sqlx::query!(
        r#"
        INSERT INTO "organizationRolePermission" ("roleId", "permission")
        SELECT "id", 'view_members' FROM "organizationRole" WHERE "isDefault"
        "#
    )
    .execute(&db)
    .await
    .unwrap();

    assert!(fetch_organization_member(&db, &owner, ORGANIZATION, &lead).await.unwrap().can_remove);
    assert!(fetch_organization_member(&db, &lead, ORGANIZATION, &lead).await.unwrap().can_leave);
}

#[tokio::test]
async fn team_lead_can_delete_their_account_only_after_transferring_the_lead() {
    let db = team_test_pool().await;
    let lead = UserId("lead".into());
    let state = test_state(db.clone());

    let refused = request_account_deletion_code(&state, &lead, Locale::default(), false).await;
    assert!(matches!(refused, Err(UserError::LeadsTeams)), "{refused:?}");

    let refused = delete_user_account(&db, state.background_queue.clone(), &lead, CODE, false).await;
    assert!(matches!(refused, Err(UserError::LeadsTeams)), "{refused:?}");
    assert_eq!(user_count(&db).await, 3);

    make_member_the_lead(&db).await;
    delete_user_account(&db, state.background_queue, &lead, CODE, false).await.unwrap();
    assert_eq!(user_count(&db).await, 2);
}

#[tokio::test]
async fn led_teams_lists_the_teams_that_block_account_deletion() {
    let db = team_test_pool().await;
    let (owner, lead, member) = (UserId("owner".into()), UserId("lead".into()), UserId("member".into()));
    // Created out of order: the list is sorted by name, ignoring upper/lowercase.
    create_team(&db, &owner, ORGANIZATION, "Support".into(), None).await.unwrap();
    create_team(&db, &owner, ORGANIZATION, "sales".into(), None).await.unwrap();

    let teams = fetch_my_led_teams(&db, &lead, false).await.unwrap();
    assert_eq!(teams.len(), 1);
    assert_eq!((teams[0].id, teams[0].name.as_str()), (TEAM, "Team"));
    assert_eq!((teams[0].organization_id, teams[0].organization_name.as_str()), (ORGANIZATION, "Test"));

    let teams = fetch_my_led_teams(&db, &owner, false).await.unwrap();
    let names: Vec<_> = teams.iter().map(|team| team.name.as_str()).collect();
    assert_eq!(names, vec!["sales", "Support"]);

    // Being in a team is not leading it. After a transfer the team moves to the new lead's list.
    assert!(fetch_my_led_teams(&db, &member, false).await.unwrap().is_empty());
    let queue = test_state(db.clone()).background_queue;
    transfer_team_lead(&db, queue, &lead, ORGANIZATION, TEAM, &member).await.unwrap();
    assert!(fetch_my_led_teams(&db, &lead, false).await.unwrap().is_empty());
    assert_eq!(fetch_my_led_teams(&db, &member, false).await.unwrap().len(), 1);

    // Archives the test organization. Changes one row in the temporary table and returns nothing.
    sqlx::query!(r#"UPDATE "organization" SET "archivedAt" = now()"#).execute(&db).await.unwrap();
    assert!(fetch_my_led_teams(&db, &owner, false).await.unwrap().is_empty());
}

#[tokio::test]
async fn leading_a_team_in_an_archived_organization_does_not_block_account_deletion() {
    let db = team_test_pool().await;
    let state = test_state(db.clone());

    // Archives the test organization. Changes one row in the temporary table and returns nothing.
    sqlx::query!(r#"UPDATE "organization" SET "archivedAt" = now()"#).execute(&db).await.unwrap();

    delete_user_account(&db, state.background_queue, &UserId("lead".into()), CODE, false).await.unwrap();
    assert_eq!(user_count(&db).await, 2);

    // Reads who leads the only team now. Changes nothing.
    let lead_id = sqlx::query_scalar!(r#"SELECT "leadId" FROM "team""#).fetch_one(&db).await.unwrap();
    assert_eq!(lead_id, "owner");
}

#[tokio::test]
async fn database_refuses_to_remove_a_lead_even_without_the_rust_checks() {
    let db = team_test_pool().await;

    // Tries to delete the lead's membership directly. Fails with "teamLeadIdFkey", so nothing changes.
    let refused = sqlx::query!(r#"DELETE FROM "organizationMember" WHERE "userId" = 'lead'"#).execute(&db).await;
    let error = OrganizationError::from(refused.unwrap_err());
    assert!(matches!(error, OrganizationError::TeamLeadTransferRequired), "{error:?}");
    assert_eq!(member_count(&db).await, 3);

    // Deletes the whole organization's team. Works, because the team and its members go away together.
    sqlx::query!(r#"DELETE FROM "team""#).execute(&db).await.unwrap();
}

#[tokio::test]
async fn owner_creates_a_team_and_becomes_creator_lead_and_member() {
    let db = team_test_pool().await;
    let owner = UserId("owner".into());

    let team_id = create_team(&db, &owner, ORGANIZATION, "Sales".into(), None).await.unwrap();

    // Reads the new team with its member rows from the temporary tables. Changes nothing.
    let team = sqlx::query!(
        r#"
        SELECT "creatorId" AS "creator_id", "leadId" AS "lead_id",
            ARRAY(SELECT "userId" FROM "teamMember" WHERE "teamId" = "team"."id") AS "members!"
        FROM "team" WHERE "id" = $1
        "#,
        team_id
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(team.creator_id.as_deref(), Some("owner"));
    assert_eq!(team.lead_id, "owner");
    assert_eq!(team.members, ["owner"]);

    let taken = create_team(&db, &owner, ORGANIZATION, "sales".into(), None).await;
    assert!(matches!(taken, Err(TeamError::NameTaken)), "{taken:?}");

    // Reads every leaderboard from the temporary table. Changes nothing. Only the created team has one:
    // the refused team must not leave a leaderboard behind.
    let leaderboards = sqlx::query!(
        r#"
        SELECT "teamId" AS "team_id!", "organizationId" AS "organization_id", "name",
            "metric"::text AS "metric!"
        FROM "leaderboard"
        "#
    )
    .fetch_all(&db)
    .await
    .unwrap();
    assert_eq!(leaderboards.len(), 1);
    assert_eq!(leaderboards[0].team_id, team_id);
    assert_eq!(leaderboards[0].organization_id, ORGANIZATION);
    assert_eq!(leaderboards[0].name, "Sales");
    assert_eq!(leaderboards[0].metric, "money");
}

#[tokio::test]
async fn only_the_organization_owner_can_create_a_team() {
    let db = team_test_pool().await;

    let refused = create_team(&db, &UserId("lead".into()), ORGANIZATION, "Sales".into(), None).await;
    assert!(matches!(refused, Err(TeamError::NotOrganizationOwner)), "{refused:?}");

    let refused = create_team(&db, &UserId("outsider".into()), ORGANIZATION, "Sales".into(), None).await;
    assert!(matches!(refused, Err(TeamError::Organization(OrganizationError::NotAMember))), "{refused:?}");
}

#[tokio::test]
async fn only_the_lead_or_the_owner_can_transfer_the_lead_and_only_to_a_team_member() {
    let db = team_test_pool().await;
    let queue = test_state(db.clone()).background_queue;
    let (owner, lead, member) = (UserId("owner".into()), UserId("lead".into()), UserId("member".into()));

    let refused = transfer_team_lead(&db, queue.clone(), &member, ORGANIZATION, TEAM, &member).await;
    assert!(matches!(refused, Err(TeamError::NotTeamLeadOrOwner)), "{refused:?}");
    let refused = transfer_team_lead(&db, queue.clone(), &lead, ORGANIZATION, TEAM, &lead).await;
    assert!(matches!(refused, Err(TeamError::AlreadyLead)), "{refused:?}");
    // "owner" is in the organization, but not in the team.
    let refused = transfer_team_lead(&db, queue.clone(), &lead, ORGANIZATION, TEAM, &owner).await;
    assert!(matches!(refused, Err(TeamError::MemberNotFound)), "{refused:?}");
    let refused = transfer_team_lead(&db, queue.clone(), &lead, ORGANIZATION, Uuid::from_u128(99), &member).await;
    assert!(matches!(refused, Err(TeamError::NotFound)), "{refused:?}");

    transfer_team_lead(&db, queue.clone(), &lead, ORGANIZATION, TEAM, &member).await.unwrap();

    // The old lead is a normal member now: they can't transfer again, and they can leave.
    let refused = transfer_team_lead(&db, queue, &lead, ORGANIZATION, TEAM, &member).await;
    assert!(matches!(refused, Err(TeamError::NotTeamLeadOrOwner)), "{refused:?}");
    leave_organization(&db, &lead, ORGANIZATION, false).await.unwrap();
}

#[tokio::test]
async fn only_the_lead_or_the_owner_can_add_an_organization_member_to_a_team() {
    let db = team_test_pool().await;
    let (owner, lead, member) = (UserId("owner".into()), UserId("lead".into()), UserId("member".into()));
    let outsider = UserId("outsider".into());

    let refused = add_team_member(&db, &outsider, ORGANIZATION, TEAM, &owner).await;
    assert!(matches!(refused, Err(TeamError::Organization(OrganizationError::NotAMember))), "{refused:?}");
    let refused = add_team_member(&db, &member, ORGANIZATION, TEAM, &owner).await;
    assert!(matches!(refused, Err(TeamError::NotTeamLeadOrOwner)), "{refused:?}");
    let refused = add_team_member(&db, &lead, ORGANIZATION, Uuid::from_u128(99), &owner).await;
    assert!(matches!(refused, Err(TeamError::NotFound)), "{refused:?}");
    let refused = add_team_member(&db, &lead, ORGANIZATION, TEAM, &outsider).await;
    assert!(matches!(refused, Err(TeamError::Organization(OrganizationError::MemberNotFound))), "{refused:?}");
    let refused = add_team_member(&db, &lead, ORGANIZATION, TEAM, &member).await;
    assert!(matches!(refused, Err(TeamError::AlreadyTeamMember)), "{refused:?}");

    // Takes "member" out of the team, so the owner (who is not in the team) can add them back.
    // Deletes one row from the temporary table and returns nothing.
    sqlx::query!(r#"DELETE FROM "teamMember" WHERE "userId" = 'member'"#).execute(&db).await.unwrap();
    add_team_member(&db, &owner, ORGANIZATION, TEAM, &member).await.unwrap();
    add_team_member(&db, &lead, ORGANIZATION, TEAM, &owner).await.unwrap();

    // Reads the user ids of everyone in the team, sorted by id. Changes nothing.
    let members = sqlx::query_scalar!(r#"SELECT "userId" FROM "teamMember" WHERE "teamId" = $1 ORDER BY "userId""#, TEAM)
        .fetch_all(&db)
        .await
        .unwrap();
    assert_eq!(members, ["lead", "member", "owner"]);
}

#[tokio::test]
async fn owner_can_transfer_the_lead_of_a_team_they_are_not_in() {
    let db = team_test_pool().await;
    let queue = test_state(db.clone()).background_queue;
    let (owner, lead, member) = (UserId("owner".into()), UserId("lead".into()), UserId("member".into()));

    let refused = transfer_team_lead(&db, queue.clone(), &owner, ORGANIZATION, TEAM, &lead).await;
    assert!(matches!(refused, Err(TeamError::AlreadyLead)), "{refused:?}");
    // The new lead must be in the team, even when it is the owner.
    let refused = transfer_team_lead(&db, queue.clone(), &owner, ORGANIZATION, TEAM, &owner).await;
    assert!(matches!(refused, Err(TeamError::MemberNotFound)), "{refused:?}");

    transfer_team_lead(&db, queue.clone(), &owner, ORGANIZATION, TEAM, &member).await.unwrap();

    // Taking over the team: the owner adds themselves, then makes themselves the lead.
    add_team_member(&db, &owner, ORGANIZATION, TEAM, &owner).await.unwrap();
    transfer_team_lead(&db, queue, &owner, ORGANIZATION, TEAM, &owner).await.unwrap();

    // Reads who leads the only team now. Changes nothing.
    let lead_id = sqlx::query_scalar!(r#"SELECT "leadId" FROM "team""#).fetch_one(&db).await.unwrap();
    assert_eq!(lead_id, "owner");
}

#[tokio::test]
async fn member_with_view_all_teams_can_list_every_team() {
    let db = team_test_pool().await;
    let (owner, member) = (UserId("owner".into()), UserId("member".into()));

    let refused = fetch_organization_teams(&db, &UserId("outsider".into()), ORGANIZATION, 15, 0).await;
    assert!(matches!(refused, Err(TeamError::Organization(OrganizationError::NotAMember))), "{refused:?}");

    let_members_view_all_teams(&db).await;
    // Sorted by name ignoring case, so "sales" comes before "Team".
    create_team(&db, &owner, ORGANIZATION, "sales".into(), None).await.unwrap();
    let (teams, total) = fetch_organization_teams(&db, &member, ORGANIZATION, 15, 0).await.unwrap();
    assert_eq!(total, 2);
    assert_eq!(teams.len(), 2);

    let (sales, team) = (&teams[0], &teams[1]);
    assert_eq!((sales.name.as_str(), sales.lead_name.as_str()), ("sales", "owner"));
    assert_eq!((sales.member_count, sales.is_member), (1, false));
    assert_eq!((team.name.as_str(), team.lead_name.as_str()), ("Team", "lead"));
    assert_eq!((team.member_count, team.is_member), (2, true));

    // The second page of size 1 has only the second team, and the total still counts both.
    let (second_page, total) = fetch_organization_teams(&db, &member, ORGANIZATION, 1, 1).await.unwrap();
    assert_eq!((second_page.len(), total), (1, 2));
    assert_eq!(second_page[0].id, TEAM);
}

#[tokio::test]
async fn owner_can_list_the_members_of_a_team_they_are_not_in() {
    let db = team_test_pool().await;
    let owner = UserId("owner".into());

    let refused = fetch_team_members(&db, &UserId("outsider".into()), ORGANIZATION, TEAM, None, 15, 0).await;
    assert!(matches!(refused, Err(TeamError::Organization(OrganizationError::NotAMember))), "{refused:?}");
    let refused = fetch_team_members(&db, &owner, ORGANIZATION, Uuid::from_u128(99), None, 15, 0).await;
    assert!(matches!(refused, Err(TeamError::NotFound)), "{refused:?}");

    // Makes "member" the lead: by name "lead" would come first, so this shows the lead really is put first.
    make_member_the_lead(&db).await;
    let page = fetch_team_members(&db, &owner, ORGANIZATION, TEAM, None, 15, 0).await.unwrap();
    let members: Vec<_> = page.members.iter().map(|member| (member.user_id.0.as_str(), member.is_lead)).collect();
    assert_eq!(members, [("member", true), ("lead", false)]);
    assert_eq!(page.total, 2);
}

#[tokio::test]
async fn only_the_lead_or_the_owner_can_remove_a_team_member_but_never_the_lead() {
    let db = team_test_pool().await;
    let (owner, lead, member) = (UserId("owner".into()), UserId("lead".into()), UserId("member".into()));

    let refused = remove_team_member(&db, &member, ORGANIZATION, TEAM, &lead).await;
    assert!(matches!(refused, Err(TeamError::NotTeamLeadOrOwner)), "{refused:?}");
    let refused = remove_team_member(&db, &owner, ORGANIZATION, TEAM, &lead).await;
    assert!(matches!(refused, Err(TeamError::LeadTransferRequired)), "{refused:?}");

    remove_team_member(&db, &lead, ORGANIZATION, TEAM, &member).await.unwrap();
    let refused = remove_team_member(&db, &lead, ORGANIZATION, TEAM, &member).await;
    assert!(matches!(refused, Err(TeamError::MemberNotFound)), "{refused:?}");

    add_team_member(&db, &lead, ORGANIZATION, TEAM, &member).await.unwrap();
    remove_team_member(&db, &owner, ORGANIZATION, TEAM, &member).await.unwrap();

    // Leaving the team never removes anyone from the organization.
    assert_eq!(member_count(&db).await, 3);
}

#[tokio::test]
async fn team_members_can_leave_the_team_except_the_lead() {
    let db = team_test_pool().await;
    let (owner, lead, member) = (UserId("owner".into()), UserId("lead".into()), UserId("member".into()));

    let refused = leave_team(&db, &lead, ORGANIZATION, TEAM).await;
    assert!(matches!(refused, Err(TeamError::LeadTransferRequired)), "{refused:?}");
    // "owner" is in the organization, but not in the team.
    let refused = leave_team(&db, &owner, ORGANIZATION, TEAM).await;
    assert!(matches!(refused, Err(TeamError::MemberNotFound)), "{refused:?}");

    leave_team(&db, &member, ORGANIZATION, TEAM).await.unwrap();
    assert_eq!(member_count(&db).await, 3);

    // Tries to delete the lead's team row directly. Fails with "teamLeadIdFkey", so nothing changes.
    let refused = sqlx::query!(r#"DELETE FROM "teamMember" WHERE "userId" = 'lead'"#).execute(&db).await;
    let error = TeamError::from(refused.unwrap_err());
    assert!(matches!(error, TeamError::TeamChanged), "{error:?}");
}

#[tokio::test]
async fn only_the_lead_or_the_owner_can_update_a_team() {
    let db = team_test_pool().await;
    let (owner, lead, member) = (UserId("owner".into()), UserId("lead".into()), UserId("member".into()));
    create_team(&db, &owner, ORGANIZATION, "Sales".into(), None).await.unwrap();

    let refused = update_team(&db, &member, ORGANIZATION, TEAM, Some("Support".into()), None).await;
    assert!(matches!(refused, Err(TeamError::NotTeamLeadOrOwner)), "{refused:?}");
    let refused = update_team(&db, &lead, ORGANIZATION, TEAM, Some("sales".into()), None).await;
    assert!(matches!(refused, Err(TeamError::NameTaken)), "{refused:?}");

    update_team(&db, &lead, ORGANIZATION, TEAM, Some("Support".into()), None).await.unwrap();
    // Changing only the upper/lowercase of a team's own name is allowed.
    update_team(&db, &owner, ORGANIZATION, TEAM, Some("SUPPORT".into()), None).await.unwrap();

    // Reads the team's name. Changes nothing.
    let name = sqlx::query_scalar!(r#"SELECT "name" FROM "team" WHERE "id" = $1"#, TEAM).fetch_one(&db).await.unwrap();
    assert_eq!(name, "SUPPORT");
}

#[tokio::test]
async fn only_the_owner_can_delete_a_team() {
    let db = team_test_pool().await;
    let queue = test_state(db.clone()).background_queue;
    let (owner, lead) = (UserId("owner".into()), UserId("lead".into()));

    let refused = delete_team(&db, queue.clone(), &lead, ORGANIZATION, TEAM).await;
    assert!(matches!(refused, Err(TeamError::NotOrganizationOwner)), "{refused:?}");

    delete_team(&db, queue.clone(), &owner, ORGANIZATION, TEAM).await.unwrap();
    let refused = delete_team(&db, queue, &owner, ORGANIZATION, TEAM).await;
    assert!(matches!(refused, Err(TeamError::NotFound)), "{refused:?}");

    // Counts the rows left in the temporary team member table. Changes nothing.
    let team_members = sqlx::query_scalar!(r#"SELECT COUNT(*) AS "count!" FROM "teamMember""#).fetch_one(&db).await.unwrap();
    assert_eq!(team_members, 0);
    assert_eq!(member_count(&db).await, 3);
}

#[tokio::test]
async fn team_routes_do_not_clash() {
    // axum panics while building the router if two routes overlap. The pool is lazy, so no database is contacted.
    let db = PgPool::connect_lazy("postgres://localhost/unused").unwrap();
    let _ = teams_routes(&test_state(db));
}

#[tokio::test]
async fn owner_can_read_a_team_they_are_not_in() {
    let db = team_test_pool().await;
    let owner = UserId("owner".into());

    let refused = fetch_team(&db, &UserId("outsider".into()), ORGANIZATION, TEAM).await;
    assert!(matches!(refused, Err(TeamError::Organization(OrganizationError::NotAMember))), "{refused:?}");
    let refused = fetch_team(&db, &owner, ORGANIZATION, Uuid::from_u128(99)).await;
    assert!(matches!(refused, Err(TeamError::NotFound)), "{refused:?}");

    // "owner" is not in the team, "member" is.
    let team = fetch_team(&db, &owner, ORGANIZATION, TEAM).await.unwrap();
    assert_eq!((team.id, team.name.as_str(), team.lead_name.as_str()), (TEAM, "Team", "lead"));
    assert_eq!((team.member_count, team.is_member), (2, false));
    assert!(fetch_team(&db, &UserId("member".into()), ORGANIZATION, TEAM).await.unwrap().is_member);
}

#[tokio::test]
async fn only_the_lead_or_the_owner_can_list_who_is_not_in_the_team() {
    let db = team_test_pool().await;
    let (owner, lead, member) = (UserId("owner".into()), UserId("lead".into()), UserId("member".into()));

    let refused = fetch_members_not_in_team(&db, &member, ORGANIZATION, TEAM, None, 15, 0).await;
    assert!(matches!(refused, Err(TeamError::NotTeamLeadOrOwner)), "{refused:?}");

    // Only "owner" is in the organization but not in the team.
    let (members, total) = fetch_members_not_in_team(&db, &lead, ORGANIZATION, TEAM, None, 15, 0).await.unwrap();
    assert_eq!((members.len(), total), (1, 1));
    assert_eq!(members[0].user_id, owner);

    remove_team_member(&db, &owner, ORGANIZATION, TEAM, &member).await.unwrap();
    let (members, total) = fetch_members_not_in_team(&db, &owner, ORGANIZATION, TEAM, Some(" "), 15, 0).await.unwrap();
    let names: Vec<_> = members.iter().map(|member| member.name.as_str()).collect();
    assert_eq!((names, total), (vec!["member", "owner"], 2));

    // The search looks at the start of the name, ignoring upper/lowercase, and never at the email.
    let (members, total) = fetch_members_not_in_team(&db, &owner, ORGANIZATION, TEAM, Some("ME"), 15, 0).await.unwrap();
    assert_eq!((members.len(), total), (1, 1));
    assert_eq!(members[0].user_id, member);
    let (members, total) = fetch_members_not_in_team(&db, &owner, ORGANIZATION, TEAM, Some("member@"), 15, 0).await.unwrap();
    assert_eq!((members.len(), total), (0, 0));
}

#[tokio::test]
async fn a_team_can_have_a_description() {
    let db = team_test_pool().await;
    let (owner, lead) = (UserId("owner".into()), UserId("lead".into()));

    // Spaces around it are cut off, and a blank one means no description.
    let sales = create_team(&db, &owner, ORGANIZATION, "Sales".into(), Some(" Sells things ".into())).await.unwrap();
    assert_eq!(description(&db, sales).await.as_deref(), Some("Sells things"));
    let blank = create_team(&db, &owner, ORGANIZATION, "Blank".into(), Some(" ".into())).await.unwrap();
    assert_eq!(description(&db, blank).await, None);

    update_team(&db, &lead, ORGANIZATION, TEAM, None, Some("Helps people".into())).await.unwrap();
    // Changing only the name keeps the description.
    update_team(&db, &lead, ORGANIZATION, TEAM, Some("Support".into()), None).await.unwrap();
    assert_eq!(description(&db, TEAM).await.as_deref(), Some("Helps people"));

    let refused = update_team(&db, &lead, ORGANIZATION, TEAM, None, Some("a".repeat(101))).await;
    assert!(matches!(refused, Err(TeamError::InvalidDescription)), "{refused:?}");

    // Changing only the description keeps the name.
    update_team(&db, &lead, ORGANIZATION, TEAM, None, Some("".into())).await.unwrap();
    let team = fetch_team(&db, &lead, ORGANIZATION, TEAM).await.unwrap();
    assert_eq!((team.name.as_str(), team.description), ("Support", None));
}

#[tokio::test]
async fn member_without_view_all_teams_lists_only_the_teams_they_are_in() {
    let db = team_test_pool().await;
    let (owner, member) = (UserId("owner".into()), UserId("member".into()));
    // "sales" is sorted before "Team", so without the filter it would be on the first page.
    create_team(&db, &owner, ORGANIZATION, "sales".into(), None).await.unwrap();

    let (teams, total) = fetch_organization_teams(&db, &member, ORGANIZATION, 1, 0).await.unwrap();
    assert_eq!((teams.len(), total), (1, 1));
    assert_eq!((teams[0].id, teams[0].is_member), (TEAM, true));
    let (second_page, total) = fetch_organization_teams(&db, &member, ORGANIZATION, 1, 1).await.unwrap();
    assert_eq!((second_page.len(), total), (0, 1));

    // The owner is not in "Team", but sees it.
    let (teams, total) = fetch_organization_teams(&db, &owner, ORGANIZATION, 15, 0).await.unwrap();
    assert_eq!((teams.len(), total), (2, 2));
    assert_eq!((teams[1].id, teams[1].is_member), (TEAM, false));

    // Someone who is in no team gets an empty list, not an error.
    leave_team(&db, &member, ORGANIZATION, TEAM).await.unwrap();
    let (teams, total) = fetch_organization_teams(&db, &member, ORGANIZATION, 15, 0).await.unwrap();
    assert_eq!((teams.len(), total), (0, 0));
}

#[tokio::test]
async fn member_can_read_a_team_only_if_they_are_in_it_or_have_view_all_teams() {
    let db = team_test_pool().await;
    let (owner, member) = (UserId("owner".into()), UserId("member".into()));
    let sales = create_team(&db, &owner, ORGANIZATION, "Sales".into(), None).await.unwrap();

    assert!(fetch_team(&db, &member, ORGANIZATION, TEAM).await.unwrap().is_member);
    let refused = fetch_team(&db, &member, ORGANIZATION, sales).await;
    assert!(matches!(refused, Err(TeamError::NotFound)), "{refused:?}");

    let_members_view_all_teams(&db).await;
    let team = fetch_team(&db, &member, ORGANIZATION, sales).await.unwrap();
    assert_eq!((team.id, team.is_member), (sales, false));
}

#[tokio::test]
async fn member_can_list_a_teams_members_only_if_they_are_in_it_or_have_view_all_teams() {
    let db = team_test_pool().await;
    let (owner, member) = (UserId("owner".into()), UserId("member".into()));
    let sales = create_team(&db, &owner, ORGANIZATION, "Sales".into(), None).await.unwrap();

    let page = fetch_team_members(&db, &member, ORGANIZATION, TEAM, None, 15, 0).await.unwrap();
    assert_eq!((page.members.len(), page.total), (2, 2));
    let refused = fetch_team_members(&db, &member, ORGANIZATION, sales, None, 15, 0).await;
    assert!(matches!(refused, Err(TeamError::NotFound)), "{refused:?}");

    let_members_view_all_teams(&db).await;
    let page = fetch_team_members(&db, &member, ORGANIZATION, sales, None, 15, 0).await.unwrap();
    assert_eq!((page.members.len(), page.total), (1, 1));
    assert_eq!(page.members[0].user_id, owner);
}

#[tokio::test]
async fn view_all_teams_does_not_allow_managing_a_team() {
    let db = team_test_pool().await;
    let queue = test_state(db.clone()).background_queue;
    let (owner, lead, member) = (UserId("owner".into()), UserId("lead".into()), UserId("member".into()));
    let sales = create_team(&db, &owner, ORGANIZATION, "Sales".into(), None).await.unwrap();
    add_team_member(&db, &owner, ORGANIZATION, sales, &lead).await.unwrap();
    let_members_view_all_teams(&db).await;

    // "member" is in TEAM and not in "Sales", and leads neither.
    for team in [TEAM, sales] {
        let refused = update_team(&db, &member, ORGANIZATION, team, Some("Mine".into()), None).await;
        assert!(matches!(refused, Err(TeamError::NotTeamLeadOrOwner)), "{refused:?}");
        let refused = add_team_member(&db, &member, ORGANIZATION, team, &member).await;
        assert!(matches!(refused, Err(TeamError::NotTeamLeadOrOwner)), "{refused:?}");
        let refused = remove_team_member(&db, &member, ORGANIZATION, team, &lead).await;
        assert!(matches!(refused, Err(TeamError::NotTeamLeadOrOwner)), "{refused:?}");
        let refused = transfer_team_lead(&db, queue.clone(), &member, ORGANIZATION, team, &member).await;
        assert!(matches!(refused, Err(TeamError::NotTeamLeadOrOwner)), "{refused:?}");
        let refused = fetch_members_not_in_team(&db, &member, ORGANIZATION, team, None, 15, 0).await;
        assert!(matches!(refused, Err(TeamError::NotTeamLeadOrOwner)), "{refused:?}");
        let refused = delete_team(&db, queue.clone(), &member, ORGANIZATION, team).await;
        assert!(matches!(refused, Err(TeamError::NotOrganizationOwner)), "{refused:?}");
    }
    let refused = create_team(&db, &member, ORGANIZATION, "Mine".into(), None).await;
    assert!(matches!(refused, Err(TeamError::NotOrganizationOwner)), "{refused:?}");
}

#[tokio::test]
async fn team_and_members_list_say_if_the_caller_can_manage_the_team() {
    let db = team_test_pool().await;
    let (owner, lead, member) = (UserId("owner".into()), UserId("lead".into()), UserId("member".into()));
    let sales = create_team(&db, &owner, ORGANIZATION, "Sales".into(), None).await.unwrap();

    // "owner" is not in the team. Pages of one member, plus an empty third page: the answer is the same on all of them.
    for (caller, expected) in [(&owner, true), (&lead, true), (&member, false)] {
        let team = fetch_team(&db, caller, ORGANIZATION, TEAM).await.unwrap();
        assert_eq!(team.can_manage_team, expected, "{caller:?}");
        for offset in 0..3 {
            let page = fetch_team_members(&db, caller, ORGANIZATION, TEAM, None, 1, offset).await.unwrap();
            assert_eq!(page.can_manage_team, expected, "{caller:?} at offset {offset}");
        }
    }

    // view_all_teams only allows viewing. "member" is not in "Sales", and "lead" leads another team, not this one.
    let_members_view_all_teams(&db).await;
    for caller in [&member, &lead] {
        let team = fetch_team(&db, caller, ORGANIZATION, sales).await.unwrap();
        assert!(!team.can_manage_team, "{caller:?}");
        let page = fetch_team_members(&db, caller, ORGANIZATION, sales, None, 15, 0).await.unwrap();
        assert!(!page.can_manage_team, "{caller:?}");
    }
}

#[tokio::test]
async fn team_members_can_be_searched_by_the_start_of_their_name() {
    let db = team_test_pool().await;
    let lead = UserId("lead".into());

    // The team has "lead" and "member". A search of only spaces is no search.
    for search in [None, Some("  ")] {
        let page = fetch_team_members(&db, &lead, ORGANIZATION, TEAM, search, 15, 0).await.unwrap();
        let names: Vec<_> = page.members.iter().map(|member| member.name.as_str()).collect();
        assert_eq!((names, page.total), (vec!["lead", "member"], 2), "{search:?}");
    }

    // Upper/lowercase is ignored, and the lead is filtered like everyone else. `total` counts only the matches.
    for (search, name) in [("ME", "member"), ("Le", "lead")] {
        let page = fetch_team_members(&db, &lead, ORGANIZATION, TEAM, Some(search), 15, 0).await.unwrap();
        let names: Vec<_> = page.members.iter().map(|member| member.name.as_str()).collect();
        assert_eq!((names, page.total), (vec![name], 1), "{search}");
    }

    // The middle of a name, the start of an email ("member@example.test") and LIKE's own wildcards find nobody.
    // The lead can still manage the team when nobody matches.
    for search in ["embe", "member@", "%", "_"] {
        let page = fetch_team_members(&db, &lead, ORGANIZATION, TEAM, Some(search), 15, 0).await.unwrap();
        assert_eq!((page.members.len(), page.total, page.can_manage_team), (0, 0, true), "{search}");
    }
}

#[tokio::test]
async fn team_says_if_the_caller_can_leave_it() {
    let db = team_test_pool().await;
    let queue = test_state(db.clone()).background_queue;
    let (owner, lead, member) = (UserId("owner".into()), UserId("lead".into()), UserId("member".into()));

    // "owner" is not in the team yet.
    for (caller, expected) in [(&member, true), (&lead, false), (&owner, false)] {
        let team = fetch_team(&db, caller, ORGANIZATION, TEAM).await.unwrap();
        assert_eq!(team.can_leave_team, expected, "{caller:?}");
    }

    // The owner is in the team now, but does not lead it.
    add_team_member(&db, &owner, ORGANIZATION, TEAM, &owner).await.unwrap();
    assert!(fetch_team(&db, &owner, ORGANIZATION, TEAM).await.unwrap().can_leave_team);

    // view_all_teams shows "Sales" to "member", who is not in it.
    let sales = create_team(&db, &owner, ORGANIZATION, "Sales".into(), None).await.unwrap();
    let_members_view_all_teams(&db).await;
    assert!(!fetch_team(&db, &member, ORGANIZATION, sales).await.unwrap().can_leave_team);

    transfer_team_lead(&db, queue, &lead, ORGANIZATION, TEAM, &member).await.unwrap();
    assert!(fetch_team(&db, &lead, ORGANIZATION, TEAM).await.unwrap().can_leave_team);
    assert!(!fetch_team(&db, &member, ORGANIZATION, TEAM).await.unwrap().can_leave_team);
}

#[tokio::test]
async fn hidden_team_looks_like_a_missing_one_to_every_action() {
    let db = team_test_pool().await;
    let queue = test_state(db.clone()).background_queue;
    let (owner, lead, member) = (UserId("owner".into()), UserId("lead".into()), UserId("member".into()));
    let sales = create_team(&db, &owner, ORGANIZATION, "Sales".into(), None).await.unwrap();

    // "member" is not in "Sales" and can't see it. The second id belongs to no team at all.
    for team in [sales, Uuid::from_u128(99)] {
        let refused = update_team(&db, &member, ORGANIZATION, team, Some("Mine".into()), None).await;
        assert!(matches!(refused, Err(TeamError::NotFound)), "{refused:?}");
        let refused = add_team_member(&db, &member, ORGANIZATION, team, &member).await;
        assert!(matches!(refused, Err(TeamError::NotFound)), "{refused:?}");
        let refused = remove_team_member(&db, &member, ORGANIZATION, team, &lead).await;
        assert!(matches!(refused, Err(TeamError::NotFound)), "{refused:?}");
        let refused = transfer_team_lead(&db, queue.clone(), &member, ORGANIZATION, team, &member).await;
        assert!(matches!(refused, Err(TeamError::NotFound)), "{refused:?}");
        let refused = fetch_members_not_in_team(&db, &member, ORGANIZATION, team, None, 15, 0).await;
        assert!(matches!(refused, Err(TeamError::NotFound)), "{refused:?}");
        let refused = leave_team(&db, &member, ORGANIZATION, team).await;
        assert!(matches!(refused, Err(TeamError::NotFound)), "{refused:?}");
        // Only the owner can delete teams, and that is checked before the team is looked up: 403 for any id.
        let refused = delete_team(&db, queue.clone(), &member, ORGANIZATION, team).await;
        assert!(matches!(refused, Err(TeamError::NotOrganizationOwner)), "{refused:?}");
    }
}

#[test]
fn view_all_teams_has_the_json_name_the_app_uses() {
    assert_eq!(serde_json::to_string(&OrganizationPermission::ViewAllTeams).unwrap(), r#""view_all_teams""#);
}

async fn let_members_view_all_teams(db: &PgPool) {
    // Gives the default role (the one "lead" and "member" have) the view_all_teams permission.
    // Adds one row to the temporary table and returns nothing.
    sqlx::query!(
        r#"
        INSERT INTO "organizationRolePermission" ("roleId", "permission")
        SELECT "id", 'view_all_teams' FROM "organizationRole" WHERE "isDefault"
        "#
    )
    .execute(db)
    .await
    .unwrap();
}

async fn description(db: &PgPool, team_id: Uuid) -> Option<String> {
    fetch_team(db, &UserId("owner".into()), ORGANIZATION, team_id).await.unwrap().description
}

async fn make_member_the_lead(db: &PgPool) {
    // Gives the test team to "member". Changes one row in the temporary table and returns nothing.
    sqlx::query!(r#"UPDATE "team" SET "leadId" = 'member'"#).execute(db).await.unwrap();
}

async fn member_count(db: &PgPool) -> i64 {
    // Counts the rows of the temporary member table. Changes nothing.
    sqlx::query_scalar!(r#"SELECT COUNT(*) AS "count!" FROM "organizationMember""#).fetch_one(db).await.unwrap()
}

async fn user_count(db: &PgPool) -> i64 {
    // Counts the rows of the temporary user table. Changes nothing.
    sqlx::query_scalar!(r#"SELECT COUNT(*) AS "count!" FROM "user""#).fetch_one(db).await.unwrap()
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

/// One organization with "owner" (owner role, not in the team), "lead" (leads the only team) and "member" (in the team).
/// "lead" has an open account deletion code (CODE).
async fn team_test_pool() -> PgPool {
    dotenvy::dotenv().ok();
    let database_url = std::env::var("DATABASE_URL").unwrap();
    PgPoolOptions::new()
        .max_connections(1)
        .after_connect(|connection, _| {
            Box::pin(async move {
                // Creates empty temporary copies of the tables, which hide the real ones on this connection, and fills
                // them with the organization described above. LIKE copies no foreign keys or triggers,
                // so the ones that remove a user from their teams and protect the lead are added by hand.
                sqlx::raw_sql(
                    r#"
                    CREATE TEMP TABLE "user" (LIKE public."user" INCLUDING ALL);
                    CREATE TEMP TABLE "organization" (LIKE public."organization" INCLUDING ALL);
                    CREATE TEMP TABLE "organizationRole" (LIKE public."organizationRole" INCLUDING ALL);
                    CREATE TEMP TABLE "organizationRolePermission" (LIKE public."organizationRolePermission" INCLUDING ALL);
                    CREATE TEMP TABLE "organizationMember" (LIKE public."organizationMember" INCLUDING ALL);
                    CREATE TEMP TABLE "team" (LIKE public."team" INCLUDING ALL);
                    CREATE TEMP TABLE "teamMember" (LIKE public."teamMember" INCLUDING ALL);
                    CREATE TEMP TABLE "leaderboard" (LIKE public."leaderboard" INCLUDING ALL);
                    CREATE TEMP TABLE "accountDeletionCode" (LIKE public."accountDeletionCode" INCLUDING ALL);

                    -- LIKE gives copied indexes new names. TeamError finds its variants by the real names, so this puts them back.
                    ALTER INDEX pg_temp."team_organizationId_lower_idx" RENAME TO "teamNameKey";
                    ALTER INDEX pg_temp."teamMember_pkey" RENAME TO "teamMemberPkey";

                    ALTER TABLE pg_temp."organizationMember" ADD CONSTRAINT "organizationMemberUserIdFkey"
                        FOREIGN KEY ("userId") REFERENCES pg_temp."user" ("id") ON DELETE CASCADE;
                    ALTER TABLE pg_temp."teamMember"
                        ADD CONSTRAINT "teamMemberTeamIdFkey" FOREIGN KEY ("teamId", "organizationId")
                            REFERENCES pg_temp."team" ("id", "organizationId") ON DELETE CASCADE,
                        ADD CONSTRAINT "teamMemberOrganizationMemberFkey" FOREIGN KEY ("organizationId", "userId")
                            REFERENCES pg_temp."organizationMember" ("organizationId", "userId") ON DELETE CASCADE;
                    ALTER TABLE pg_temp."team" ADD CONSTRAINT "teamLeadIdFkey"
                        FOREIGN KEY ("id", "leadId") REFERENCES pg_temp."teamMember" ("teamId", "userId")
                        DEFERRABLE INITIALLY DEFERRED;

                    INSERT INTO pg_temp."user" ("id", "name", "email", "emailVerified", "createdAt", "updatedAt")
                    SELECT id, id, id || '@example.test', true, now(), now()
                    FROM unnest(ARRAY['owner', 'lead', 'member']) AS id;

                    INSERT INTO pg_temp."organization" ("id", "name", "slug")
                    VALUES ('00000000-0000-0000-0000-000000000001', 'Test', 'test');

                    INSERT INTO pg_temp."organizationRole" ("id", "organizationId", "name", "isOwner", "isDefault")
                    VALUES
                        ('00000000-0000-0000-0000-000000000002', '00000000-0000-0000-0000-000000000001', 'Owner', true, false),
                        ('00000000-0000-0000-0000-000000000003', '00000000-0000-0000-0000-000000000001', 'Member', false, true);

                    INSERT INTO pg_temp."organizationMember" ("organizationId", "userId", "roleId")
                    VALUES
                        ('00000000-0000-0000-0000-000000000001', 'owner', '00000000-0000-0000-0000-000000000002'),
                        ('00000000-0000-0000-0000-000000000001', 'lead', '00000000-0000-0000-0000-000000000003'),
                        ('00000000-0000-0000-0000-000000000001', 'member', '00000000-0000-0000-0000-000000000003');

                    INSERT INTO pg_temp."team" ("id", "organizationId", "name", "creatorId", "leadId")
                    VALUES ('00000000-0000-0000-0000-000000000004', '00000000-0000-0000-0000-000000000001', 'Team', 'owner', 'lead');

                    INSERT INTO pg_temp."teamMember" ("teamId", "organizationId", "userId")
                    VALUES
                        ('00000000-0000-0000-0000-000000000004', '00000000-0000-0000-0000-000000000001', 'lead'),
                        ('00000000-0000-0000-0000-000000000004', '00000000-0000-0000-0000-000000000001', 'member');
                    "#,
                )
                .execute(&mut *connection)
                .await?;

                // Saves an account deletion code for "lead" that expires in 10 minutes, in the temporary table.
                // Returns nothing.
                sqlx::query!(
                    r#"
                    INSERT INTO "accountDeletionCode" ("userId", "codeHash", "expiresAt", "createdAt")
                    VALUES ('lead', $1, now() + INTERVAL '10 minutes', now())
                    "#,
                    hash_email_otp(CODE),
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
