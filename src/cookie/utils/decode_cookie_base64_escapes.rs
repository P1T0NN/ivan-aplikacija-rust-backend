pub(crate) fn decode_cookie_base64_escapes(value: &str) -> String {
    // shortcut: handles uppercase escapes for +, /, and =. Use a full decoder for arbitrary cookie values.
    value
        .replace("%2B", "+")
        .replace("%2F", "/")
        .replace("%3D", "=")
}
