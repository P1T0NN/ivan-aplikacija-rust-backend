/// Builds a literal, case-insensitive SQL LIKE prefix pattern for a bound parameter.
pub fn prefix_search_pattern(search: &str) -> String {
    let escaped = search
        .trim()
        .to_lowercase()
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    
    format!("{escaped}%")
}
