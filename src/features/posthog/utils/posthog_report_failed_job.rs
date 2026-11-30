use serde_json::json;
use uuid::Uuid;

use crate::features::posthog::utils::posthog_report_exception::posthog_report_exception;

pub(crate) fn posthog_report_failed_job(
    job_id: Uuid,
    job_type: &str,
    attempt_count: i16,
    reason: &'static str,
) {
    posthog_report_exception(
        reason,
        [
            ("job_id", json!(job_id)),
            ("job_type", json!(job_type)),
            ("attempt_count", json!(attempt_count)),
        ],
    );
}
