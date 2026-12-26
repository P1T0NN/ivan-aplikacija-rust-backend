use crate::features::emails::{
    emails_config::EMAILS_CONFIG,
    templates::generic::{
        footer_email_template::footer_email_template, header_email_template::header_email_template,
    },
};
use crate::features::translations::{
    translations_types::Locale,
    utils::translate::translate,
};

// Full sign-in email for Better Auth's emailOTP plugin: shows the 6-digit code the user types into the app,
// in the language given by `locale`. `expires_in_minutes` is how long the code works, as Better Auth sent it.
// No button or link on purpose: signing in happens in the app.
// `code` was checked to be 6 digits, but it is still escaped, like everything put into HTML.
// Layout: gray page -> header -> content (title, big code, instructions, ignore note) -> footer.
// Email clients ignore most CSS, so the layout uses tables and inline styles only.
pub fn send_sign_in_code_email_template(code: &str, expires_in_minutes: u32, locale: Locale) -> String {
    let texts = &translate(locale).send_sign_in_code;

    // Puts the minutes into the text's `{minutes}` placeholder.
    let instructions = texts.instructions.replace("{minutes}", &expires_in_minutes.to_string());

    format!(
        r#"<!DOCTYPE html>
<html lang="{lang}">
<head>
  <meta charset="UTF-8">
  <meta name="viewport" content="width=device-width, initial-scale=1.0">
  <title>{title}</title>
</head>
<body style="margin:0;padding:0;background-color:{page_background};">
  <!-- Preview text: shown next to the subject in the inbox list, hidden inside the email. -->
  <div style="display:none;max-height:0;overflow:hidden;opacity:0;">{preview_text}</div>
  <table role="presentation" width="100%" cellpadding="0" cellspacing="0" border="0" style="width:100%;background-color:{page_background};">
    <tr>
      <td style="padding:32px 16px;">
        {header}
        <table role="presentation" width="100%" cellpadding="0" cellspacing="0" border="0" style="width:100%;max-width:600px;margin:0 auto;background-color:{card_background};">
          <tr>
            <td style="padding:32px;font-family:{font_family};color:{text};">
              <h1 style="margin:0 0 24px 0;font-size:24px;line-height:32px;font-weight:700;color:{text};">{title}</h1>
              <table role="presentation" cellpadding="0" cellspacing="0" border="0" style="margin:0 0 24px 0;">
                <tr>
                  <td style="padding:16px 24px;border:1px solid {border};border-radius:6px;background-color:{page_background};">
                    <span style="font-family:'Courier New',Courier,monospace;font-size:32px;line-height:40px;font-weight:700;letter-spacing:8px;color:{text};">{code}</span>
                  </td>
                </tr>
              </table>
              <p style="margin:0 0 24px 0;font-size:16px;line-height:24px;color:{text};">{instructions}</p>
              <p style="margin:0;font-size:14px;line-height:20px;color:{muted_text};">{ignore_note}</p>
            </td>
          </tr>
        </table>
        {footer}
      </td>
    </tr>
  </table>
</body>
</html>"#,
        lang = locale.code(),
        title = texts.title,
        preview_text = texts.preview_text,
        instructions = instructions,
        ignore_note = texts.ignore_note,
        page_background = EMAILS_CONFIG.page_background_color,
        card_background = EMAILS_CONFIG.card_background_color,
        font_family = EMAILS_CONFIG.font_family,
        text = EMAILS_CONFIG.text_color,
        muted_text = EMAILS_CONFIG.muted_text_color,
        border = EMAILS_CONFIG.border_color,
        header = header_email_template(),
        footer = footer_email_template(locale),
        // Escapes the code for display as visible text (`<` and `&` become safe entities).
        code = html_escape::encode_text(code),
    )
}
