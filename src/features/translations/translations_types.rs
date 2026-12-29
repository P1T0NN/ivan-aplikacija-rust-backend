use serde::{Deserialize, Serialize};

/// Language of the texts to use, sent by the frontend as a lowercase code ("en").
/// A missing or unknown code falls back to English, so an email is always sent.
/// `Serialize` writes the same code, so a background job can keep the language in its payload.
/// To add a language: add a variant here, then fix every `match` the compiler points to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Locale {
    #[default]
    #[serde(other)]
    En,
}

impl Locale {
    /// The code for the HTML `lang` attribute, so email clients and screen readers know the language.
    pub fn code(self) -> &'static str {
        match self {
            Locale::En => "en",
        }
    }
}
