use resend_rs::{Resend, types::CreateEmailBaseOptions};

use crate::features::{
    emails::templates::send_sign_in_code_email_template::send_sign_in_code_email_template,
    resend::resend_errors::ResendError,
    translations::{translations_types::Locale, utils::translate::translate},
};

// Sends the "your sign-in code" email with the 6-digit code Better Auth made.
pub async fn send_sign_in_code_email(
    resend: &Resend,
    from: &str,
    to: &str,
    code: &str,
    expires_in_minutes: u32,
    locale: Locale,
) -> Result<(), ResendError> {
    let subject = translate(locale).send_sign_in_code.subject;
    let html = send_sign_in_code_email_template(code, expires_in_minutes, locale);

    // Builds one email: sender, one recipient, subject line, and the HTML body.
    let email = CreateEmailBaseOptions::new(from, [to], subject).with_html(&html);

    // Sends the email through the Resend API. Returns Resend's email ID on success, which we do not need.
    match resend.emails.send(email).await {
        Ok(_) => Ok(()),
        Err(error) => Err(ResendError::Send(error)),
    }
}
