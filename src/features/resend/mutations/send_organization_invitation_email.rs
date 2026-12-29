use std::time::Duration;

use resend_rs::{Resend, types::CreateEmailBaseOptions};

use crate::features::{
    emails::templates::send_organization_invitation_email_template::send_organization_invitation_email_template,
    resend::resend_errors::ResendError,
    translations::{translations_types::Locale, utils::translate::translate},
};

// How long to wait for Resend's answer. Jobs run one at a time, so a request that hangs would block all of them.
const SEND_TIMEOUT: Duration = Duration::from_secs(30);

// Sends the "you're invited to join {organization}" email. It has no link: it tells the reader to accept the
// invitation in the app (Organizations → Invitations and requests).
// `idempotency_key` names this one email: if Resend gets the same key again within 24 hours, it does not send it twice.
pub async fn send_organization_invitation_email(
    resend: &Resend,
    from: &str,
    to: &str,
    organization_name: &str,
    inviter_name: &str,
    locale: Locale,
    idempotency_key: &str,
) -> Result<(), ResendError> {
    // The subject is plain text, not HTML, so the organization name goes in as it is (no escaping).
    let subject = translate(locale)
        .send_organization_invitation
        .subject
        .replace("{organization}", organization_name);
    let html = send_organization_invitation_email_template(organization_name, inviter_name, locale);

    // Builds one email: sender, one recipient, subject line, the HTML body, and the key that prevents duplicates.
    let email = CreateEmailBaseOptions::new(from, [to], &subject)
        .with_html(&html)
        .with_idempotency_key(idempotency_key);

    // Sends the email through the Resend API. Returns Resend's email ID on success, which we do not need.
    // The outer Err means the timeout passed first; the inner Err means Resend failed.
    match tokio::time::timeout(SEND_TIMEOUT, resend.emails.send(email)).await {
        Ok(Ok(_)) => Ok(()),
        Ok(Err(error)) => Err(ResendError::Send(error)),
        Err(_) => Err(ResendError::TimedOut),
    }
}
