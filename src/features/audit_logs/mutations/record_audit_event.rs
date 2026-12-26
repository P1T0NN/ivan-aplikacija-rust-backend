use sqlx::PgPool;

use crate::{
    clock::clock_utils::clock_now,
    features::{background_queue::background_queue_types::BackgroundTask, user::user_types::UserId},
};

// SYSTEM DESIGN: This mutation itself will be in a Background Queue and won't run on its own.
pub fn record_audit_event(
    db: &PgPool,
    actor_id: UserId,
    action: String,
    target_type: String,
    target_id: String,
) -> BackgroundTask {
    let now = clock_now();
    let db = db.clone();

    // NOTE FOR ME: Box::pin here must be like this, to satisfy BackgroundTask type, or if it isn't then because of our
    // BackgroundTask return type if we do not have Box::pin satisfying it, it will have error.
    // Real syntax that does what we want here is async move { ... }
    // Whatever is inside it wont run if it wasn't triggered by Future, in which in our case is BackgroundTask type which we return directly as a BackgroundTask.
    // That means that the queue we built in run_background_queue_worker.rs can trigger this because it is a future and thats exactly what we want!!!
    // Why? Because if we moved code outside of async move { ... } as normally we would, then if the caller awaited the insert directly, it would wait for PostgreSQL
    // So for further understanding. Lets say we moved the logic outside of async move {...} here and we called fire_and_forget if it was hypothetically possible, what would happen is
    // actual core function of the mutation we call my record_audit_event with fire_and_forget will actually slow down the main mutation and wait on the audit log. Meanwhile,
    // if we keep it in async move {...} what would happen is some Future has to trigger it WHICH IN OUR CASE IS
    // BACKGROUND QUEUE (WORKER WE CALL THAT CHECKS THIS IN WHILE LOOP)! Meaning it won't run without the trigger WHICH IS EXACTLY WHAT WE WANT!!
    // That is how Future works and how I understand it now.
    Box::pin(async move {
        // Inserts one audit log row and reports the number of rows inserted.
        let insert_audit_log = sqlx::query!(
            r#"
            INSERT INTO "auditLogs" ("actorId", "action", "targetType", "targetId", "createdAt")
            VALUES ($1, $2, $3, $4, $5)
            "#,
            actor_id.0,
            action,
            target_type,
            target_id,
            now
        )
        .execute(&db)
        .await;

        if let Err(error) = insert_audit_log {
            eprintln!("Failed to insert audit log: {error}");
        }
    })
}
