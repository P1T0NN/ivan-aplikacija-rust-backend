use crate::features::jobs::jobs_types::JobsConfig;

pub const JOBS_CONFIG: JobsConfig = JobsConfig {
    normal_retry_time_in_minutes: 1,
    last_retry_time_in_minutes: 30,
};

// The job types, saved in "job"."jobType". enqueue_job gets one of these, and dispatch_job runs the function for it.
// Don't change the text of a type while jobs with it are still waiting: they would fail as unknown.
pub const INVITE_USER_BY_EMAIL_JOB: &str = "invite_user_by_email";
pub const SYNC_ORGANIZATION_SUBSCRIPTION_JOB: &str = "sync_organization_subscription";
