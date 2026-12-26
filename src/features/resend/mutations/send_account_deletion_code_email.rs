use resend_rs::{Resend, types::CreateEmailBaseOptions};

use crate::features::{
    emails::templates::send_account_deletion_code_email_template::send_account_deletion_code_email_template,
    resend::resend_errors::ResendError,
    translations::{translations_types::Locale, utils::translate::translate},
};

// Sends the "your code to delete your account" email with the 6-digit code.
pub async fn send_account_deletion_code_email(
    resend: &Resend,
    from: &str,
    to: &str,
    code: &str,
    locale: Locale,
) -> Result<(), ResendError> {
    let subject = translate(locale).send_account_deletion_code.subject;
    let html = send_account_deletion_code_email_template(code, locale);

    // Builds one email: sender, one recipient, subject line, and the HTML body.
    let email = CreateEmailBaseOptions::new(from, [to], subject).with_html(&html);

    // Sends the email through the Resend API. Returns Resend's email ID on success, which we do not need.
    match resend.emails.send(email).await {
        Ok(_) => Ok(()),
        Err(error) => Err(ResendError::Send(error)),
    }
}
