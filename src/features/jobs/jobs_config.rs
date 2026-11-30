use crate::features::jobs::jobs_types::JobsConfig;

pub const JOBS_CONFIG: JobsConfig = JobsConfig {
    normal_retry_time_in_minutes: 1,
    last_retry_time_in_minutes: 30,
};