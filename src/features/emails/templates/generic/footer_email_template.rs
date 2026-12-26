use crate::features::{
    emails::emails_config::EMAILS_CONFIG,
    translations::{
        translations_types::Locale,
        utils::translate::translate,
    },
};

// Bottom of every email: a divider, then small gray text saying who sent it and not to reply.
// Email clients ignore most CSS, so the layout uses a table and inline styles only.
// It is a standalone 600px table: stack header, content and footer tables one after another.
pub fn footer_email_template(locale: Locale) -> String {
    let texts = &translate(locale).footer;

    format!(
        r#"<table role="presentation" width="100%" cellpadding="0" cellspacing="0" border="0" style="width:100%;max-width:600px;margin:0 auto;background-color:{card_background};border-bottom-left-radius:8px;border-bottom-right-radius:8px;">
  <tr>
    <td style="padding:24px 32px;border-top:1px solid {border};font-family:{font_family};font-size:12px;line-height:18px;color:{muted_text};text-align:center;">
      <p style="margin:0 0 4px 0;">{sent_by}</p>
      <p style="margin:0;">{do_not_reply}</p>
    </td>
  </tr>
</table>"#,
        card_background = EMAILS_CONFIG.card_background_color,
        border = EMAILS_CONFIG.border_color,
        font_family = EMAILS_CONFIG.font_family,
        muted_text = EMAILS_CONFIG.muted_text_color,
        sent_by = texts.sent_by,
        do_not_reply = texts.do_not_reply,
    )
}
