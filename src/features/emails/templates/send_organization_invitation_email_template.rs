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

// Full invitation email: someone invited the reader to join an organization, in the language given by `locale`.
// No button or link: invitations are accepted only in the app (Organizations → Invitations and requests),
// and `how_to_accept` tells the reader where that is.
// `organization_name` and `inviter_name` were typed by users, so they are HTML-escaped before they go into the email:
// a name like `<b>Evil</b>` shows up as text instead of changing the email.
// Layout: gray page -> header -> content (title, intro, how to accept, expiry note) -> footer.
// Email clients ignore most CSS, so the layout uses tables and inline styles only.
pub fn send_organization_invitation_email_template(
    organization_name: &str,
    inviter_name: &str,
    locale: Locale,
) -> String {
    let texts = &translate(locale).send_organization_invitation;

    // Escapes the names for display as visible text (`<` and `&` become safe entities).
    let organization = html_escape::encode_text(organization_name);
    let inviter = html_escape::encode_text(inviter_name);

    // Puts the escaped names into the texts' `{organization}` and `{inviter}` placeholders.
    let title = texts.title.replace("{organization}", &organization);
    let preview_text = texts
        .preview_text
        .replace("{organization}", &organization)
        .replace("{inviter}", &inviter);
    let intro = texts
        .intro
        .replace("{organization}", &organization)
        .replace("{inviter}", &inviter);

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
              <h1 style="margin:0 0 16px 0;font-size:24px;line-height:32px;font-weight:700;color:{text};">{title}</h1>
              <p style="margin:0 0 24px 0;font-size:16px;line-height:24px;color:{text};">{intro}</p>
              <p style="margin:0 0 24px 0;font-size:16px;line-height:24px;color:{text};">{how_to_accept}</p>
              <p style="margin:0;font-size:14px;line-height:20px;color:{muted_text};">{expiry_note}</p>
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
        title = title,
        preview_text = preview_text,
        intro = intro,
        how_to_accept = texts.how_to_accept,
        expiry_note = texts.expiry_note,
        page_background = EMAILS_CONFIG.page_background_color,
        card_background = EMAILS_CONFIG.card_background_color,
        font_family = EMAILS_CONFIG.font_family,
        text = EMAILS_CONFIG.text_color,
        muted_text = EMAILS_CONFIG.muted_text_color,
        header = header_email_template(),
        footer = footer_email_template(locale),
    )
}
