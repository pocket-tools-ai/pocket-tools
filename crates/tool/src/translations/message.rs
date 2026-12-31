use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

/// A text the tool shows. `{name}` in it stands for a value given as it is shown.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    untagged,
    expecting = "a message is a text, or a text for each plural form: { \"one\": \"{count} item\", \"other\": \"{count} items\" }, always with \"other\""
)]
pub enum Message {
    Text(String),
    Plural(PluralForms),
}

/// The plural form each language uses for a `count` is the one Unicode's CLDR
/// says. `other` serves for those left out.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PluralForms {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zero: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub one: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub two: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub few: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub many: Option<String>,
    pub other: String,
}

impl Message {
    pub(crate) fn is_plural(&self) -> bool {
        matches!(self, Message::Plural(_))
    }

    /// Those of all its plural forms: "one item" may leave the count out.
    pub(crate) fn placeholders(&self) -> BTreeSet<&str> {
        match self {
            Message::Text(text) => placeholders_in(text).collect(),
            Message::Plural(forms) => forms.texts().flat_map(placeholders_in).collect(),
        }
    }
}

impl PluralForms {
    fn texts(&self) -> impl Iterator<Item = &str> {
        [&self.zero, &self.one, &self.two, &self.few, &self.many]
            .into_iter()
            .flatten()
            .chain([&self.other])
            .map(String::as_str)
    }
}

/// A placeholder of which nothing is said stays as it is written.
pub(super) fn filled(text: &str, value_of: impl Fn(&str) -> Option<String>) -> String {
    let mut filled = String::new();
    let mut rest = text;
    while let Some((before, after_brace)) = rest.split_once('{') {
        filled.push_str(before);
        let value = after_brace.split_once('}').and_then(|(name, after)| {
            let value = is_placeholder_name(name).then(|| value_of(name)).flatten();
            value.map(|value| (value, after))
        });
        if let Some((value, after)) = value {
            filled.push_str(&value);
            rest = after;
        } else {
            filled.push('{');
            rest = after_brace;
        }
    }
    filled + rest
}

fn placeholders_in(text: &str) -> impl Iterator<Item = &str> {
    text.split('{')
        .skip(1)
        .filter_map(|after_brace| after_brace.split_once('}'))
        .map(|(name, _)| name)
        .filter(|name| is_placeholder_name(name))
}

fn is_placeholder_name(name: &str) -> bool {
    !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(json: &str) -> Message {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn a_placeholder_is_a_name_between_braces() {
        let text = message(r#""{who} said { hi } to {other_one} {} {unclosed""#);
        assert_eq!(text.placeholders(), BTreeSet::from(["who", "other_one"]));
    }

    #[test]
    fn a_plural_form_may_leave_the_count_out() {
        let items = message(r#"{ "one": "one item", "other": "{count} items" }"#);
        assert!(items.is_plural());
        assert_eq!(items.placeholders(), BTreeSet::from(["count"]));
    }

    #[test]
    fn a_plural_always_has_the_form_that_serves_for_the_rest() {
        for wrong in [
            r#"{ "one": "one item" }"#,
            r#"{ "other": "a", "lots": "b" }"#,
            "3",
        ] {
            let error = serde_json::from_str::<Message>(wrong).unwrap_err();
            assert!(error.to_string().contains("plural form"), "{error}");
        }
    }
}
