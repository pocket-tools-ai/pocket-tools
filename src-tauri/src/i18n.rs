use std::collections::HashMap;

use serde_json::Value;

const CATALAN: &str = "ca";
pub const ENGLISH: &str = "en";

const PAGE_MESSAGES: [(&str, &str); 2] = [
    (CATALAN, include_str!("../../ui/messages/ca.json")),
    (ENGLISH, include_str!("../../ui/messages/en.json")),
];

/// `t!` reads the page's own messages from here on, in the device's language. A push may be
/// handled before the app starts: whoever may run first calls it, and later calls do nothing.
pub fn init_i18n() {
    let messages = PAGE_MESSAGES.map(|(language, messages)| {
        let messages: Value = serde_json::from_str(messages).expect("the page's messages are JSON");
        // The namespace `t!` looks in when a key names none.
        let namespaces = HashMap::from([("home".to_string(), messages)]);
        (language.to_string(), namespaces)
    });
    sonix_i18n::init(
        HashMap::from(messages),
        Some(language_of_the_device().to_string()),
    )
    .expect("both languages have the same messages");
}

pub fn language_of_the_device() -> &'static str {
    sys_locale::get_locale().map_or(CATALAN, |locale| supported_language(&locale))
}

/// Catalan for the rest, as the page falls back to.
fn supported_language(locale: &str) -> &'static str {
    match locale.split(['-', '_']).next() {
        Some(ENGLISH) => ENGLISH,
        _ => CATALAN,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_language_the_app_does_not_speak_is_answered_in_catalan() {
        for (locale, language) in [
            ("en-GB", ENGLISH),
            ("en_US", ENGLISH),
            ("ca-ES", CATALAN),
            ("fr-FR", CATALAN),
        ] {
            assert_eq!(supported_language(locale), language, "{locale}");
        }
    }

    #[test]
    fn the_pages_messages_are_read_in_each_language() {
        init_i18n();
        let in_language = |language| {
            sonix_i18n::t_impl("push_checking_for_messages", None)
                .lang(language)
                .to_string()
        };
        assert_eq!(in_language(CATALAN), "Comprovant si hi ha missatges…");
        assert_eq!(in_language(ENGLISH), "Checking for messages…");
    }
}
