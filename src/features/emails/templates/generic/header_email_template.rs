use crate::features::emails::emails_config::EMAILS_CONFIG;

// Top of every email: the app name on a white card with a divider below it.
// Email clients ignore most CSS, so the layout uses a table and inline styles only.
// It is a standalone 600px table: stack header, content and footer tables one after another.
pub fn header_email_template() -> String {
    format!(
        r#"<table role="presentation" width="100%" cellpadding="0" cellspacing="0" border="0" style="width:100%;max-width:600px;margin:0 auto;background-color:{card_background};border-top-left-radius:8px;border-top-right-radius:8px;">
  <tr>
    <td style="padding:24px 32px;border-bottom:1px solid {border};font-family:{font_family};">
      <span style="font-size:22px;font-weight:700;line-height:28px;color:{primary};">{app_name}</span>
    </td>
  </tr>
</table>"#,
        card_background = EMAILS_CONFIG.card_background_color,
        border = EMAILS_CONFIG.border_color,
        font_family = EMAILS_CONFIG.font_family,
        primary = EMAILS_CONFIG.primary_color,
        app_name = EMAILS_CONFIG.app_name,
    )
}
