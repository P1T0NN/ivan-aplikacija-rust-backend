use axum::{Extension, extract::State, http::StatusCode};
use uuid::Uuid;

use crate::{
    errors::AppResult,
    features::{
        auth::auth_types::AuthenticatedUser,
        ratelimit::{mutations::consume_ratelimit::consume_ratelimit, ratelimit_config::TRANSFER_TEAM_LEAD},
        teams::{mutations::transfer_team_lead::transfer_team_lead, teams_types::TransferTeamLeadRequest},
        validation::validation_types::{AppPath, ValidatedJson},
    },
    state::AppState,
};

// POST /organizations/{organization_id}/teams/{team_id}/transfer-lead, logged-in users only (see teams_routes.rs).
// Body: { "userId": "..." }. The team's lead or the organization's owner makes another member of the team its lead;
// the old lead stays in it as a normal member. The rules live in the transfer_team_lead mutation. Answers 204 No Content.
// "Transfer to team creator" uses this too: the frontend sends the creator's user id.
// 404 "organization" if the caller is not a member of it,
// 404 "team" if the team is not in this organization or the caller may not see it,
// 403 if the caller is neither the team's lead nor the owner, 409 if the picked user already leads the team,
// 404 "team member" if the new lead is not in the team, 409 if the team changed between the checks and the transfer.
// ValidatedJson must be the last argument: it reads the request body, and axum allows only one body reader, last.
pub async fn transfer_team_lead_endpoint(
    State(state): State<AppState>,
    Extension(caller): Extension<AuthenticatedUser>,
    AppPath((organization_id, team_id)): AppPath<(Uuid, Uuid)>,
    ValidatedJson(payload): ValidatedJson<TransferTeamLeadRequest>,
) -> AppResult<StatusCode> {
    if let Err(error) = consume_ratelimit(&state, Some(&caller.user_id), TRANSFER_TEAM_LEAD).await {
        return Err(error.into());
    }

    transfer_team_lead(
        &state.db,
        state.background_queue,
        &caller.user_id,
        organization_id,
        team_id,
        &payload.user_id,
    )
    .await?;

    Ok(StatusCode::NO_CONTENT)
}
