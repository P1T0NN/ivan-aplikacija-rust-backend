use axum::{Router, middleware, routing::{delete, post}};

use crate::{
    features::{
        auth::auth_middleware::require_authenticated,
        user::handlers::{
            delete_user_account_endpoint::delete_user_account_endpoint,
            request_account_deletion_code_endpoint::request_account_deletion_code_endpoint,
        },
    },
    state::AppState,
};

// The caller's own account ("me" = the logged-in user, so no user id in the path).
// require_authenticated rejects anonymous callers with 401 and gives handlers the caller as Extension<AuthenticatedUser>.
pub fn user_routes(state: &AppState) -> Router<AppState> {
    Router::new()
        // Deleting an account takes two calls: POST emails a 6-digit code, DELETE /me with that code deletes it.
        .route("/me/account-deletion/code", post(request_account_deletion_code_endpoint))
        .route("/me", delete(delete_user_account_endpoint))
        .route_layer(middleware::from_fn_with_state(state.clone(), require_authenticated))
}
