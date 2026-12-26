use crate::features::emails::emails_types::EmailsConfig;

// Every email template reads its colors from here, so all emails look the same.
pub const EMAILS_CONFIG: EmailsConfig = EmailsConfig {
    app_name: "Ivan Aplikacija",           // Shown in the header and footer of every email.
    primary_color: "#2563EB",              // Brand blue: app name, links, buttons.
    text_on_primary_color: "#FFFFFF",      // Text placed on top of the primary color (button labels).
    page_background_color: "#F4F4F5",      // Light gray behind the email card.
    card_background_color: "#FFFFFF",      // White card that holds header, content and footer.
    text_color: "#18181B",                 // Main body text, near black.
    muted_text_color: "#71717A",           // Secondary text: footer, small notes.
    border_color: "#E4E4E7",               // Thin dividers between header, content and footer.
    font_family: "-apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, Helvetica, Arial, sans-serif",
};
