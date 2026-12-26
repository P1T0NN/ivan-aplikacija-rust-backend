use rust_starting_template::features::{
    emails::templates::{
        send_organization_invitation_email_template::send_organization_invitation_email_template,
        send_sign_in_code_email_template::send_sign_in_code_email_template,
    },
    resend::resend_types::SendSignInCodeEmailRequest,
    translations::translations_types::Locale,
};
use serde_json::json;

fn locale_from(body: serde_json::Value) -> Locale {
    serde_json::from_value::<SendSignInCodeEmailRequest>(body).unwrap().locale
}

#[test]
fn reads_the_locale_and_falls_back_to_english() {
    let base = json!({ "email": "user@example.test", "code": "004271", "expiresInMinutes": 5 });

    assert_eq!(locale_from(base.clone()), Locale::En, "missing locale");

    for locale in ["en", "xx", ""] {
        let mut body = base.clone();
        body["locale"] = json!(locale);
        assert_eq!(locale_from(body), Locale::En, "{locale:?}");
    }
}

#[test]
fn sign_in_code_email_shows_the_code_and_minutes() {
    let html = send_sign_in_code_email_template("004271", 7, Locale::En);

    assert!(html.contains(r#"<html lang="en">"#));
    assert!(html.contains("004271"), "{html}");
    assert!(html.contains("It works for 7 minutes."), "{html}");
    assert!(!html.contains("{minutes}"), "{html}");
    assert!(!html.contains("{app_name}"), "{html}");
    assert!(!html.contains("href="), "the email must have no link: {html}");
}

#[test]
fn invitation_email_has_no_link_and_no_unfilled_placeholders() {
    let html = send_organization_invitation_email_template("Acme", "Ana", Locale::En);

    assert!(html.contains("Organizations → Invitations and requests"), "{html}");
    assert!(!html.contains("{organization}"), "{html}");
    assert!(!html.contains("{inviter}"), "{html}");
    assert!(!html.contains("href="), "the email must have no link: {html}");
}
