use resend_rs::{Resend, types::CreateEmailBaseOptions};

use crate::features::{
    emails::templates::send_organization_invitation_email_template::send_organization_invitation_email_template,
    resend::resend_errors::ResendError,
    translations::{translations_types::Locale, utils::translate::translate},
};

// Sends the "you're invited to join {organization}" email. It has no link: it tells the reader to accept the
// invitation in the app (Organizations → Invitations and requests).
pub async fn send_organization_invitation_email(
    resend: &Resend,
    from: &str,
    to: &str,
    organization_name: &str,
    inviter_name: &str,
    locale: Locale,
) -> Result<(), ResendError> {
    // The subject is plain text, not HTML, so the organization name goes in as it is (no escaping).
    let subject = translate(locale)
        .send_organization_invitation
        .subject
        .replace("{organization}", organization_name);
    let html = send_organization_invitation_email_template(organization_name, inviter_name, locale);

    // Builds one email: sender, one recipient, subject line, and the HTML body.
    let email = CreateEmailBaseOptions::new(from, [to], &subject).with_html(&html);

    // Sends the email through the Resend API. Returns Resend's email ID on success, which we do not need.
    match resend.emails.send(email).await {
        Ok(_) => Ok(()),
        Err(error) => Err(ResendError::Send(error)),
    }
}
