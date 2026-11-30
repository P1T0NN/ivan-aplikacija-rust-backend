pub fn is_admin(role: Option<&str>) -> bool {
    role.is_some_and(|roles| roles.split(',').any(|role| role == "admin"))
}
