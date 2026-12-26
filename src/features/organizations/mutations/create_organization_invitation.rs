use uuid::Uuid;

use crate::{
    features::{
        background_queue::{background_queue_types::BackgroundTask, utils::fire_and_forget::fire_and_forget},
        organizations::{
            helpers::{
                invite_user_by_email::invite_user_by_email,
                require_organization_permission::require_organization_permission,
            },
            organizations_errors::OrganizationError,
            organizations_types::OrganizationPermission,
        },
        translations::translations_types::Locale,
        user::user_types::UserId,
    },
    state::AppState,
};

// The caller invites someone to the organization by typing an email address.
// Only users who already have an account on the platform get an invitation. The caller is never told whether
// that email has an account or already has an invitation: the answer is the same either way.
// To keep even the answer's timing the same, only the permission check happens here; looking up the email,
// saving the invitation and sending the email run afterwards on the background queue (fire_and_forget).
// NotAMember if the caller is not a member, InsufficientRole without invite_members, AlreadyMember if a member of
// this organization already uses that email (safe to say: it is about this organization, not the platform). Anything after that is
// never reported to the caller; failures in the background are written to the server log.
// Takes `state` and `caller_id` by value (owned, not borrowed): the background task runs after the request has
// finished, so it must own what it uses. The endpoint gives them away, since it doesn't need them after this call.
pub async fn create_organization_invitation(
    state: AppState,
    caller_id: UserId,
    organization_id: Uuid,
    email: String,
    locale: Locale,
) -> Result<(), OrganizationError> {
    // 1. The caller must be a member with the invite_members permission.
    // This one is safe to answer: it only tells the caller about themselves.
    require_organization_permission(&state.db, &caller_id, organization_id, OrganizationPermission::InviteMembers).await?;

    // 2. The email must not belong to someone who is already a member of this organization.
    // This one is safe to answer too: it only says who is in *this* organization (members can already see each other),
    // not whether an email has an account on the platform. It runs here, before the answer, so the caller can be told.
    // Checks whether any member of the organization has a user account with this email (ignoring case). Changes nothing.
    // Returns true if such a member exists, false if not. Err(sqlx::Error) if the database call fails.
    // `!` tells sqlx EXISTS(...) is never NULL, so the value is `bool`, not `Option<bool>`.
    let is_already_member = sqlx::query_scalar!(
        r#"
        SELECT EXISTS (
            SELECT 1
            FROM "organizationMember"
            JOIN "user" ON "user"."id" = "organizationMember"."userId"
            WHERE "organizationMember"."organizationId" = $1 AND lower("user"."email") = lower($2)
        ) AS "is_member!"
        "#,
        organization_id,
        email
    )
    .fetch_one(&state.db)
    .await?;

    if is_already_member {
        return Err(OrganizationError::AlreadyMember);
    }

    // 3. Do the rest in the background, so the answer takes the same time whether or not the email has an account.
    // `async move` moves `state`, `caller_id` and `email` into the task, so the task owns them: no copies are made.
    // The queue handle is taken out first, because after the move `state` belongs to the task.
    // Cloning a BackgroundQueue only makes another handle to the same queue (fire_and_forget needs its own).
    let background_queue = state.background_queue.clone();

    let task: BackgroundTask = Box::pin(async move {
        let invite = invite_user_by_email(&state, &caller_id, organization_id, &email, locale).await;

        if let Err(error) = invite {
            eprintln!("Failed to send an invitation to organization {organization_id}: {error}");
        }
    });

    fire_and_forget(background_queue, task);

    Ok(())
}
