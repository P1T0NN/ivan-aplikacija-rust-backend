use chrono::{DateTime, Utc};
use uuid::Uuid;

pub struct AuditLog {
    pub id: Uuid,
    pub actor_id: String,
    pub action: String,
    pub target_type: String,
    pub target_id: String,
    pub created_at: DateTime<Utc>
}