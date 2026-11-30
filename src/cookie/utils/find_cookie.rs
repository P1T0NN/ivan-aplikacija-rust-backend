use axum::http::{HeaderMap, header::COOKIE};

/// Returns the first value in the request whose cookie name matches.
pub(crate) fn find_cookie<'a>(headers: &'a HeaderMap, names: &[&str]) -> Option<&'a str> {
    for header in headers.get_all(COOKIE) {
        // Check explanation below for why let ... else ... is here
        let Ok(text) = header.to_str() else {
            continue;
        };

        // The code above I didn't know I can use. How I understood how my let ... else ... finally functions? Since I know
        // how if let functions, I tried following below:
        // if let Ok(text) = header.to_str() {
        //      text
        // } else {
        //      continue;
        // }
        // 
        // While I wrote it correct, this wouldn't work. Because in my "for pair in text.split..." my "text' would be out of scope"
        // Then it clicked to me. We can do let ... else ... instead. Now it is cleaner and it works the same.
        // This below is the DRY version, it also functions but we write more, let else is just alternative and its cleaner.
        /*
        let text = match header.to_str() {
            Ok(text) => text,
            Err(_) => continue,
        };
        */

        for pair in text.split(';') {
            let Some((name, value)) = pair.trim().split_once('=') else {
                continue;
            };

            // ALTERNATIVE CODE: This above is the same as the below. Same how if let functions, just we do it with let ... else ...
            /*
            let (name, value) = match pair.trim().split_once('=') {
                Some(parts) => parts,
                None => continue,
            };
            */

            if names.contains(&name) {
                return Some(value);
            }
        }
    }

    None
}
 