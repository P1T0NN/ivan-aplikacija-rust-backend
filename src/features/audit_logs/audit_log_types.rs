use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::features::user::user_types::UserId;

pub struct AuditLog {
    pub id: Uuid,
    pub actor_id: UserId,
    pub action: String,
    pub target_type: String,
    pub target_id: String,
    pub created_at: DateTime<Utc>
}