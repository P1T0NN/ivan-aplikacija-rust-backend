// What GET /organizations/{organization_id}/members/{user_id} says the caller may do to the member.
// Every table used here is a TEMP copy on the test's only connection, so the real tables are never read or changed.
use rust_starting_template::features::{
    organizations::queries::fetch_organization_member::fetch_organization_member, user::user_types::UserId,
};
use sqlx::{PgPool, postgres::PgPoolOptions};
use uuid::Uuid;

const ORGANIZATION: Uuid = Uuid::from_u128(1);

#[tokio::test]
async fn member_page_says_what_the_caller_may_do() {
    let db = members_test_pool().await;

    // (caller, target, [canChangeRole, canTransferOwnership, canRemove, canLeave, canViewSales])
    let cases = [
        ("owner", "viewer", [true, true, true, false, true]),
        ("owner", "owner", [false, false, false, false, true]),
        ("viewer", "manager", [false, false, false, false, false]),
        ("viewer", "viewer", [false, false, false, true, true]),
        ("manager", "viewer", [true, false, true, false, false]),
        ("manager", "owner", [false, false, false, false, false]),
        ("manager", "manager", [true, false, false, true, true]),
    ];

    for (caller, target, expected) in cases {
        let member = fetch_organization_member(&db, &UserId(caller.into()), ORGANIZATION, &UserId(target.into()))
            .await
            .unwrap();
        // Read from the JSON, so the names the app uses are checked too.
        let json = serde_json::to_value(&member).unwrap();
        let flags = ["canChangeRole", "canTransferOwnership", "canRemove", "canLeave", "canViewSales"].map(|name| json[name].as_bool());

        assert_eq!(json["userId"], target);
        assert_eq!(flags, expected.map(Some), "{caller} opens {target}");
    }
}

/// One organization with "owner" (owner role), "viewer" (only view_members)
/// and "manager" (view_members, change_member_roles and remove_members).
async fn members_test_pool() -> PgPool {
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

                    INSERT INTO pg_temp."user" ("id", "name", "email", "emailVerified", "createdAt", "updatedAt")
                    SELECT id, id, id || '@example.test', true, now(), now()
                    FROM unnest(ARRAY['owner', 'viewer', 'manager']) AS id;

                    INSERT INTO pg_temp."organization" ("id", "name", "slug")
                    VALUES ('00000000-0000-0000-0000-000000000001', 'Test', 'test');

                    INSERT INTO pg_temp."organizationRole" ("id", "organizationId", "name", "isOwner", "isDefault")
                    VALUES
                        ('00000000-0000-0000-0000-000000000002', '00000000-0000-0000-0000-000000000001', 'Owner', true, false),
                        ('00000000-0000-0000-0000-000000000003', '00000000-0000-0000-0000-000000000001', 'Viewer', false, true),
                        ('00000000-0000-0000-0000-000000000004', '00000000-0000-0000-0000-000000000001', 'Manager', false, false);

                    INSERT INTO pg_temp."organizationRolePermission" ("roleId", "permission")
                    VALUES
                        ('00000000-0000-0000-0000-000000000003', 'view_members'),
                        ('00000000-0000-0000-0000-000000000004', 'view_members'),
                        ('00000000-0000-0000-0000-000000000004', 'change_member_roles'),
                        ('00000000-0000-0000-0000-000000000004', 'remove_members');

                    INSERT INTO pg_temp."organizationMember" ("organizationId", "userId", "roleId")
                    VALUES
                        ('00000000-0000-0000-0000-000000000001', 'owner', '00000000-0000-0000-0000-000000000002'),
                        ('00000000-0000-0000-0000-000000000001', 'viewer', '00000000-0000-0000-0000-000000000003'),
                        ('00000000-0000-0000-0000-000000000001', 'manager', '00000000-0000-0000-0000-000000000004');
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
