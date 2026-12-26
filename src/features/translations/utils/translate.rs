use crate::features::{
    emails::{emails_types::EmailsTranslations, translations::emails_en::EMAILS_EN},
    translations::translations_types::Locale,
};

/// Returns every email text in the given language.
pub fn translate(locale: Locale) -> &'static EmailsTranslations {
    match locale {
        Locale::En => &EMAILS_EN,
    }
}
