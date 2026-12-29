use axum::{Extension, Json, extract::State, http::StatusCode};

use crate::{
    errors::AppResult,
    features::{
        auth::auth_types::AuthenticatedUser,
        organizations::{
            mutations::create_organization::create_organization,
            organizations_config::SUBSCRIPTION_PAYMENTS_ENABLED,
            organizations_types::{CreateOrganizationRequest, CreateOrganizationResponse},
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
// Answers 201 with { "organizationId", "needsPayment", "trialEndsAt" }. `needsPayment` true: it is locked until the owner pays, so the
// app should ask for the payment link right away. Always false while payments are off, and for the user's free trial.
// `trialEndsAt`: when the free trial ends, null if the organization didn't get one.
// ValidatedJson must be the last argument: it reads the request body, and axum allows only one body reader, last.
pub async fn create_organization_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    ValidatedJson(payload): ValidatedJson<CreateOrganizationRequest>,
) -> AppResult<(StatusCode, Json<CreateOrganizationResponse>)> {
    if let Err(error) = consume_ratelimit(&state, Some(&caller.user_id), CREATE_ORGANIZATION).await {
        return Err(error.into());
    }

    let time_zone = match payload.time_zone {
        Some(time_zone) => time_zone,
        None => DEFAULT_TIME_ZONE,
    };

    let organization = create_organization(
        &state.db,
        caller.user_id,
        payload.name,
        payload.currency,
        time_zone,
        SUBSCRIPTION_PAYMENTS_ENABLED,
    )
    .await?;

    Ok((StatusCode::CREATED, Json(organization)))
}
