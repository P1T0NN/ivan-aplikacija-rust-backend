// Garde custom validator for text that will be turned into a slug (for example an organization name).
// Registered on a field with `#[garde(custom(validate_slug))]`.
//
// Allowed: a-z, A-Z, 0-9, spaces, hyphens, and accented Latin letters (U+00C0 to U+024F)
// that slugify turns into exactly one letter (Č -> c, é -> e, ñ -> n).
// Rejected: letters that become more than one letter (Æ -> ae, ß -> ss, Œ -> oe), all other symbols,
// Cyrillic, Chinese, emoji, tabs and newlines.
// At least one letter or digit is required, so "---" and "   " are rejected (they would make an empty slug).
//
// Because every allowed character becomes at most one character in the slug,
// the slug made from the name is never longer than the name.
pub fn validate_slug(value: &str, _context: &()) -> garde::Result {
    let mut has_letter_or_digit = false;

    for character in value.chars() {
        let is_ascii_letter_or_digit = character.is_ascii_alphanumeric();

        let is_accented_latin = matches!(character, '\u{00C0}'..='\u{024F}');
        // deunicode is the table slugify uses: Some("c") for 'Č', Some("ae") for 'Æ'.
        let becomes_one_letter = match deunicode::deunicode_char(character) {
            Some(replacement) => replacement.len() == 1 && replacement.chars().all(|c| c.is_ascii_alphabetic()),
            None => false,
        };
        let is_one_letter_latin = is_accented_latin && becomes_one_letter;

        let is_space_or_hyphen = character == ' ' || character == '-';

        if is_ascii_letter_or_digit || is_one_letter_latin {
            has_letter_or_digit = true;
            continue;
        }

        if !is_space_or_hyphen {
            return Err(garde::Error::new(
                "use only letters, digits, spaces and hyphens",
            ));
        }
    }

    if !has_letter_or_digit {
        return Err(garde::Error::new("include at least one letter or digit"));
    }

    Ok(())
}
