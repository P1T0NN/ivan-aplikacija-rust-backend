use rust_starting_template::features::emails::utils::{
    generate_email_otp::generate_email_otp, hash_email_otp::hash_email_otp,
};

#[test]
fn generated_codes_are_six_digits() {
    for _ in 0..1000 {
        let code = generate_email_otp();
        assert_eq!(code.len(), 6, "{code}");
        assert!(code.chars().all(|character| character.is_ascii_digit()), "{code}");
    }
}

#[test]
fn hash_is_stable_and_differs_per_code() {
    assert_eq!(hash_email_otp("004271"), hash_email_otp("004271"));
    assert_ne!(hash_email_otp("004271"), hash_email_otp("004272"));
    // SHA-256 as base64 without padding is always 43 characters.
    assert_eq!(hash_email_otp("004271").len(), 43);
}
