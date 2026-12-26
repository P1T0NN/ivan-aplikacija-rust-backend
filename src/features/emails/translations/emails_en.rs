use const_format::formatcp;

use crate::features::{
    organizations::organizations_config::ORGANIZATION_INVITATION_EXPIRES_IN_DAYS,
    user::user_config::ACCOUNT_DELETION_CODE_EXPIRES_IN_MINUTES,
    emails::{
        emails_config::EMAILS_CONFIG,
        emails_types::{
            EmailsTranslations, FooterTemplateEmailTranslations, SendAccountDeletionCodeTemplateEmailTranslations,
            SendOrganizationInvitationTemplateEmailTranslations, SendSignInCodeTemplateEmailTranslations,
        },
    },
};

// All English email texts in one bundle. `translate(Locale::En)` returns this.
pub const EMAILS_EN: EmailsTranslations = EmailsTranslations {
    send_sign_in_code: SEND_SIGN_IN_CODE_TEMPLATE_EMAIL_TRANSLATIONS_EN,
    send_organization_invitation: SEND_ORGANIZATION_INVITATION_TEMPLATE_EMAIL_TRANSLATIONS_EN,
    send_account_deletion_code: SEND_ACCOUNT_DELETION_CODE_TEMPLATE_EMAIL_TRANSLATIONS_EN,
    footer: FOOTER_TEMPLATE_EMAIL_TRANSLATIONS_EN,
};

// `formatcp!` is `format!` for consts: it builds the finished text at compile time.
// A `{name}` without a matching `name = ...` value is a compile error.
// The code is not in any of these texts: the template shows it on its own, big, between `title` and `instructions`.
// It is kept out of the subject and preview text on purpose, so it doesn't show up in inbox lists and notifications.
// `{minutes}` stays in the text as it is (written `{{minutes}}` inside `formatcp!`): the template fills it in,
// because Better Auth sends how long each code works.
pub const SEND_SIGN_IN_CODE_TEMPLATE_EMAIL_TRANSLATIONS_EN: SendSignInCodeTemplateEmailTranslations = SendSignInCodeTemplateEmailTranslations {
    subject: "Your sign-in code",
    title: formatcp!("Your {app_name} sign-in code", app_name = EMAILS_CONFIG.app_name),
    preview_text: formatcp!("Use this code to sign in to {app_name}.", app_name = EMAILS_CONFIG.app_name),
    instructions: "Enter this code in the app to sign in. It works for {minutes} minutes.",
    ignore_note: "If you didn't try to sign in, you can ignore this email.",
};

pub const FOOTER_TEMPLATE_EMAIL_TRANSLATIONS_EN: FooterTemplateEmailTranslations = FooterTemplateEmailTranslations {
    sent_by: formatcp!("This email was sent by {app_name}.", app_name = EMAILS_CONFIG.app_name),
    do_not_reply: "This is an automated message, please do not reply.",
};

// `{organization}` and `{inviter}` stay in the text as they are: the template replaces them when it builds the email.
// Inside `formatcp!` they are written `{{organization}}`, because a single `{...}` there means "insert a value".
pub const SEND_ORGANIZATION_INVITATION_TEMPLATE_EMAIL_TRANSLATIONS_EN: SendOrganizationInvitationTemplateEmailTranslations = SendOrganizationInvitationTemplateEmailTranslations {
    subject: "You're invited to join {organization}",
    title: "You're invited to join {organization}",
    preview_text: formatcp!(
        "{{inviter}} invited you to join {{organization}} on {app_name}.",
        app_name = EMAILS_CONFIG.app_name,
    ),
    intro: formatcp!(
        "{{inviter}} invited you to join {{organization}} on {app_name}. Accept the invitation to become a member.",
        app_name = EMAILS_CONFIG.app_name,
    ),
    how_to_accept: formatcp!(
        "Open {app_name} and go to Organizations → Invitations and requests to accept it.",
        app_name = EMAILS_CONFIG.app_name,
    ),
    expiry_note: formatcp!(
        "This invitation expires in {expires_in} days. If you did not expect it, you can safely ignore this email.",
        expires_in = ORGANIZATION_INVITATION_EXPIRES_IN_DAYS,
    ),
};

// The code is not in any of these texts: the template shows it on its own, big, between `intro` and `expiry_note`.
// It is kept out of the subject and preview text on purpose, so it doesn't show up in inbox lists and notifications.
pub const SEND_ACCOUNT_DELETION_CODE_TEMPLATE_EMAIL_TRANSLATIONS_EN: SendAccountDeletionCodeTemplateEmailTranslations = SendAccountDeletionCodeTemplateEmailTranslations {
    subject: formatcp!("Your code to delete your {app_name} account", app_name = EMAILS_CONFIG.app_name),
    title: "Confirm deleting your account",
    preview_text: formatcp!(
        "Use this code to permanently delete your {app_name} account. It expires in {expires_in} minutes.",
        app_name = EMAILS_CONFIG.app_name,
        expires_in = ACCOUNT_DELETION_CODE_EXPIRES_IN_MINUTES,
    ),
    intro: "Enter this code in the app to permanently delete your account and all of its data:",
    expiry_note: formatcp!(
        "This code expires in {expires_in} minutes.",
        expires_in = ACCOUNT_DELETION_CODE_EXPIRES_IN_MINUTES,
    ),
    ignore_note: "If you did not ask to delete your account, ignore this email. Nothing will happen to your account.",
};
