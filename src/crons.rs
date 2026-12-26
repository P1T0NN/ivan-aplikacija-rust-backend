use std::time::Duration;

use sqlx::PgPool;
use tokio::time::sleep;

use crate::features::{
    jobs::mutations::delete_successful_jobs::delete_successful_jobs,
    leaderboards::mutations::award_leaderboard_prizes::award_leaderboard_prizes,
    organizations::mutations::delete_expired_archived_organizations::delete_expired_archived_organizations,
    ratelimit::mutations::delete_expired_ratelimit_buckets::delete_expired_ratelimit_buckets,
};

pub fn spawn_crons(db: &PgPool) {
    let jobs_db = db.clone();
    tokio::spawn(async move {
        loop {
            if let Err(error) = delete_successful_jobs(&jobs_db).await {
                eprintln!("Successful job cleanup failed: {error}");
            }
            sleep(Duration::from_secs(24 * 60 * 60)).await;
        }
    });

    // Once a day: deletes organizations archived longer ago than their restore period (30 days).
    let organizations_db = db.clone();
    tokio::spawn(async move {
        loop {
            if let Err(error) = delete_expired_archived_organizations(&organizations_db).await {
                eprintln!("Archived organization cleanup failed: {error}");
            }
            sleep(Duration::from_secs(24 * 60 * 60)).await;
        }
    });

    // Once an hour: gives out the leaderboard prizes of organizations whose month has just ended. Hourly, because
    // midnight comes at a different moment in every time zone.
    let leaderboards_db = db.clone();
    tokio::spawn(async move {
        loop {
            if let Err(error) = award_leaderboard_prizes(&leaderboards_db).await {
                eprintln!("Leaderboard prizes failed: {error}");
            }
            sleep(Duration::from_secs(60 * 60)).await;
        }
    });

    let db = db.clone();

    tokio::spawn(async move {
        loop {
            if let Err(error) = delete_expired_ratelimit_buckets(&db).await {
                eprintln!("rate-limit database cleanup failed: {error}");
            }

            sleep(Duration::from_secs(60 * 60)).await;
        }
    });
}
