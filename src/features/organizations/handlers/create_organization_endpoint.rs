use axum::{Extension, extract::State, http::StatusCode};

use crate::{
    errors::AppResult,
    features::{
        auth::auth_types::AuthenticatedUser,
        organizations::{
            mutations::create_organization::create_organization,
            organizations_types::CreateOrganizationRequest,
        },
        ratelimit::{mutations::consume_ratelimit::consume_ratelimit, ratelimit_config::CREATE_ORGANIZATION},
        validation::validation_types::ValidatedJson,
    },
    state::AppState,
    utils::time_zones::time_zones_config::DEFAULT_TIME_ZONE,
};

// POST /organizations, logged-in users only (see organizations_routes.rs).
// Body: { "name": "...", "currency": "USD", "timeZone": "Europe/Belgrade" }. Creates an organization with the caller as its owner.
// `currency` is "USD" or "EUR"; USD when it is missing.
// `timeZone` is the name of any time zone that exists; DEFAULT_TIME_ZONE when it is missing.
// ValidatedJson must be the last argument: it reads the request body, and axum allows only one body reader, last.
pub async fn create_organization_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    ValidatedJson(payload): ValidatedJson<CreateOrganizationRequest>,
) -> AppResult<StatusCode> {
    if let Err(error) = consume_ratelimit(&state, Some(&caller.user_id), CREATE_ORGANIZATION).await {
        return Err(error.into());
    }

    let time_zone = match payload.time_zone {
        Some(time_zone) => time_zone,
        None => DEFAULT_TIME_ZONE,
    };

    if let Err(error) =
        create_organization(&state.db, caller.user_id, payload.name, payload.currency, time_zone).await
    {
        return Err(error.into());
    }

    Ok(StatusCode::CREATED)
}
