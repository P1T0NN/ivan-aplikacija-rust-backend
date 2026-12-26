// "page_size" -> "pageSize", "items[0].user_id" -> "items[0].userId": every letter after an underscore
// becomes uppercase and the underscore is dropped. Everything else stays as it is.
//
// Performance: safe to call, no measurable cost.
// - Runs only when validation fails, once per failing field (validation_errors.rs). Valid requests never reach it.
// - Reads each character of a short field name once and allocates one String, sized up front with
//   `with_capacity` so it never grows. That takes nanoseconds.
// - The field name has to become a String for the error response anyway; the only extra work is checking each
//   character for '_'. Parsing JSON, building the error response and the network are all far slower.
pub fn snake_to_camel_case(name: &str) -> String {
    let mut camel = String::with_capacity(name.len());
    let mut uppercase_next = false;
    
    for character in name.chars() {
        if character == '_' {
            uppercase_next = true;
        } else if uppercase_next {
            camel.extend(character.to_uppercase());
            uppercase_next = false;
        } else {
            camel.push(character);
        }
    }
    
    camel
}
