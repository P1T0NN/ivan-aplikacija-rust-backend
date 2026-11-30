use axum::{Router, extract::DefaultBodyLimit, middleware, routing::post};

use crate::{features::auth::auth_middleware::require_authenticated, state::AppState};

use super::{
    handlers::upload_to_r2_endpoint::upload_to_r2_endpoint, uploads_config::UPLOADS_CONFIG,
};

pub fn upload_routes(state: &AppState) -> Router<AppState> {
    Router::new()
        .route(
            "/uploads",
            post(upload_to_r2_endpoint).layer(DefaultBodyLimit::max(
                UPLOADS_CONFIG.max_input_bytes + UPLOADS_CONFIG.max_multipart_overhead_bytes,
            )),
        )
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            require_authenticated,
        ))
}
