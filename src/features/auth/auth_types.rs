#[derive(Clone)]
pub struct AuthenticatedUser {
    pub user_id: String,
    pub role: Option<String>,
}
