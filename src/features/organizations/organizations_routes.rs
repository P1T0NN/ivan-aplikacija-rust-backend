use axum::{Router, middleware, routing::{delete, get, post}};

use crate::{
    features::{
        auth::auth_middleware::require_authenticated,
        organizations::handlers::{
            accept_my_organization_invitation_endpoint::accept_my_organization_invitation_endpoint,
            cancel_my_organization_join_request_endpoint::cancel_my_organization_join_request_endpoint,
            decline_my_organization_invitation_endpoint::decline_my_organization_invitation_endpoint,
            fetch_my_organization_invitations_endpoint::fetch_my_organization_invitations_endpoint,
            fetch_my_organization_join_requests_endpoint::fetch_my_organization_join_requests_endpoint,
            revoke_organization_invitation_endpoint::revoke_organization_invitation_endpoint,
            accept_organization_join_request_endpoint::accept_organization_join_request_endpoint,
            archive_organization_endpoint::archive_organization_endpoint,
            decline_organization_join_request_endpoint::decline_organization_join_request_endpoint,
            create_organization_endpoint::create_organization_endpoint,
            create_organization_invitation_endpoint::create_organization_invitation_endpoint,
            create_organization_role_endpoint::create_organization_role_endpoint,
            delete_organization_role_endpoint::delete_organization_role_endpoint,
            fetch_my_organizations_endpoint::fetch_my_organizations_endpoint,
            fetch_my_owned_organizations_endpoint::fetch_my_owned_organizations_endpoint,
            fetch_organization_endpoint::fetch_organization_endpoint,
            fetch_organization_join_code_endpoint::fetch_organization_join_code_endpoint,
            fetch_organization_join_requests_endpoint::fetch_organization_join_requests_endpoint,
            fetch_organization_member_endpoint::fetch_organization_member_endpoint,
            fetch_organization_members_endpoint::fetch_organization_members_endpoint,
            fetch_organization_pending_invitations_endpoint::fetch_organization_pending_invitations_endpoint,
            fetch_organization_role_endpoint::fetch_organization_role_endpoint,
            fetch_organization_roles_endpoint::fetch_organization_roles_endpoint,
            fetch_all_organization_roles_endpoint::fetch_all_organization_roles_endpoint,
            leave_organization_endpoint::leave_organization_endpoint,
            regenerate_organization_join_code_endpoint::regenerate_organization_join_code_endpoint,
            remove_organization_member_endpoint::remove_organization_member_endpoint,
            request_to_join_organization_endpoint::request_to_join_organization_endpoint,
            restore_organization_endpoint::restore_organization_endpoint,
            transfer_organization_ownership_endpoint::transfer_organization_ownership_endpoint,
            update_organization_endpoint::update_organization_endpoint,
            update_organization_member_role_endpoint::update_organization_member_role_endpoint,
            update_organization_role_endpoint::update_organization_role_endpoint,
        },
    },
    state::AppState,
};

// Organization routes. Any logged-in user may call them (no admin check):
// require_authenticated rejects anonymous callers with 401 and gives handlers the caller as Extension<AuthenticatedUser>.
pub fn organizations_routes(state: &AppState) -> Router<AppState> {
    Router::new()
        // Same path, two methods: GET lists the caller's organizations, POST creates one.
        .route("/organizations", post(create_organization_endpoint).get(fetch_my_organizations_endpoint))
        // The join code comes in the JSON body. "join" is a fixed path, so axum matches it before any
        // "/organizations/{organization_id}" route would.
        .route("/organizations/join", post(request_to_join_organization_endpoint))
        // {organization_id} is read by the handler's AppPath<Uuid>.
        // Same path, three methods: GET reads the organization and the caller's role in it,
        // PATCH renames it (new name in the JSON body), DELETE archives it (the owner can restore it for 30 days, then the daily cron deletes it for good).
        .route(
            "/organizations/{organization_id}",
            get(fetch_organization_endpoint)
                .patch(update_organization_endpoint)
                .delete(archive_organization_endpoint),
        )
        // {organization_id} is read by the handler's AppPath<Uuid>. No body.
        .route("/organizations/{organization_id}/restore", post(restore_organization_endpoint))
        // {organization_id} is read by the handler's AppPath<Uuid>. No body.
        // Its own path, not DELETE /members/{user_id}: the caller never needs to know or send their own user id.
        .route("/organizations/{organization_id}/leave", post(leave_organization_endpoint))
        // {organization_id} is read by the handler's AppPath<Uuid>; ?page=1 by its AppQuery.
        .route("/organizations/{organization_id}/members", get(fetch_organization_members_endpoint))
        // {organization_id} is read by the handler's AppPath<Uuid>; ?page=1 by its AppQuery.
        // Same path, two methods: GET lists the roles (?page=1), POST creates one (name and permissions in the JSON body).
        .route(
            "/organizations/{organization_id}/roles",
            get(fetch_organization_roles_endpoint).post(create_organization_role_endpoint),
        )
        // {organization_id} is read by the handler's AppPath<Uuid>. No query string: every role in one list,
        // for pickers like "Change role". "all" is a fixed segment, so axum matches it before "/roles/{role_id}".
        .route(
            "/organizations/{organization_id}/roles/all",
            get(fetch_all_organization_roles_endpoint),
        )
        // {organization_id} and {role_id} are read by the handler's AppPath<(Uuid, Uuid)>.
        // Same path, three methods: GET reads one role with its permissions, PATCH renames it and/or replaces
        // its permissions, DELETE deletes it.
        .route(
            "/organizations/{organization_id}/roles/{role_id}",
            get(fetch_organization_role_endpoint)
                .patch(update_organization_role_endpoint)
                .delete(delete_organization_role_endpoint),
        )
        // {organization_id} and {user_id} are read by the handler's AppPath<(Uuid, UserId)>.
        // Same path, three methods: GET reads the member, PATCH changes the member's role (new role id in the JSON body),
        // DELETE removes the member.
        .route(
            "/organizations/{organization_id}/members/{user_id}",
            get(fetch_organization_member_endpoint)
                .patch(update_organization_member_role_endpoint).delete(remove_organization_member_endpoint),
        )
        // {organization_id} is read by the handler's AppPath<Uuid>; the new owner's user id comes in the JSON body.
        // POST, not PATCH: it is an action that changes two members at once, not an edit of one resource.
        .route(
            "/organizations/{organization_id}/transfer-ownership",
            post(transfer_organization_ownership_endpoint),
        )
        // {organization_id} is read by the handler's AppPath<Uuid>.
        // Same path, two methods: GET lists the open invitations (?page=1), POST invites an email (in the JSON body).
        .route(
            "/organizations/{organization_id}/invitations",
            get(fetch_organization_pending_invitations_endpoint).post(create_organization_invitation_endpoint),
        )
        // {organization_id} is read by the handler's AppPath<Uuid>; ?page=1 by its AppQuery.
        .route(
            "/organizations/{organization_id}/join-requests",
            get(fetch_organization_join_requests_endpoint),
        )
        // {organization_id} and {request_id} are read by the handler's AppPath<(Uuid, Uuid)>. No body.
        // Two separate POST actions (like transfer-ownership), not a PATCH of the request's status.
        .route(
            "/organizations/{organization_id}/join-requests/{request_id}/accept",
            post(accept_organization_join_request_endpoint),
        )
        .route(
            "/organizations/{organization_id}/join-requests/{request_id}/decline",
            post(decline_organization_join_request_endpoint),
        )
        // {organization_id} is read by the handler's AppPath<Uuid>. GET reads the current join code.
        .route("/organizations/{organization_id}/join-code", get(fetch_organization_join_code_endpoint))
        // {organization_id} is read by the handler's AppPath<Uuid>. No body.
        // POST, not PATCH: the client does not send the new value, the server makes it.
        .route(
            "/organizations/{organization_id}/join-code/regenerate",
            post(regenerate_organization_join_code_endpoint),
        )
        // {organization_id} and {invitation_id} are read by the handler's AppPath<(Uuid, Uuid)>.
        // DELETE cancels a pending invitation (the invited user can no longer accept it).
        .route(
            "/organizations/{organization_id}/invitations/{invitation_id}",
            delete(revoke_organization_invitation_endpoint),
        )
        // The caller's own invitations and join requests ("me" = the logged-in user, so no user id in the path).
        // ?page=1 is read by the list handlers' AppQuery; {invitation_id} and {request_id} by AppPath<Uuid>.
        .route("/me/invitations", get(fetch_my_organization_invitations_endpoint))
        .route("/me/invitations/{invitation_id}/accept", post(accept_my_organization_invitation_endpoint))
        .route("/me/invitations/{invitation_id}/decline", post(decline_my_organization_invitation_endpoint))
        .route("/me/join-requests", get(fetch_my_organization_join_requests_endpoint))
        .route("/me/join-requests/{request_id}/cancel", post(cancel_my_organization_join_request_endpoint))
        // Every organization the caller owns, for the "Delete account" screen (no paging, no query string).
        .route("/me/owned-organizations", get(fetch_my_owned_organizations_endpoint))
        .route_layer(middleware::from_fn_with_state(state.clone(), require_authenticated))
}
