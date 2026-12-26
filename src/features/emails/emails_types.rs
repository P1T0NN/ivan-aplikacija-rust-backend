pub struct EmailsConfig {
    pub app_name: &'static str,
    pub primary_color: &'static str,
    pub text_on_primary_color: &'static str,
    pub page_background_color: &'static str,
    pub card_background_color: &'static str,
    pub text_color: &'static str,
    pub muted_text_color: &'static str,
    pub border_color: &'static str,
    pub font_family: &'static str,
}

pub struct FooterTemplateEmailTranslations {
    pub sent_by: &'static str,
    pub do_not_reply: &'static str,
}

// Texts of the sign-in code email: the code is shown big between `title` and `instructions`.
// `{minutes}` in `instructions` is a placeholder: the template replaces it with how long the code works,
// which Better Auth sends with each code. No button or link: the user types the code into the app.
pub struct SendSignInCodeTemplateEmailTranslations {
    pub subject: &'static str,
    pub title: &'static str,
    pub preview_text: &'static str,
    pub instructions: &'static str,
    pub ignore_note: &'static str,
}

// Texts of the organization invitation email. `{organization}` and `{inviter}` are placeholders:
// the template replaces them with the organization's name and the inviting user's name when it builds the email.
// No button or link: `how_to_accept` tells the reader where to accept it in the app.
pub struct SendOrganizationInvitationTemplateEmailTranslations {
    pub subject: &'static str,
    pub title: &'static str,
    pub preview_text: &'static str,
    pub intro: &'static str,
    pub how_to_accept: &'static str,
    pub expiry_note: &'static str,
}

// Texts of the account deletion code email: the code is shown big between `intro` and `expiry_note`.
// No button or link: the user types the code into the app.
pub struct SendAccountDeletionCodeTemplateEmailTranslations {
    pub subject: &'static str,
    pub title: &'static str,
    pub preview_text: &'static str,
    pub intro: &'static str,
    pub expiry_note: &'static str,
    pub ignore_note: &'static str,
}

// Every email text of one language. Each language file (emails_en.rs, ...) has one const of this type,
// so the compiler refuses to build if a language is missing a text.
pub struct EmailsTranslations {
    pub send_sign_in_code: SendSignInCodeTemplateEmailTranslations,
    pub send_organization_invitation: SendOrganizationInvitationTemplateEmailTranslations,
    pub send_account_deletion_code: SendAccountDeletionCodeTemplateEmailTranslations,
    pub footer: FooterTemplateEmailTranslations,
}

