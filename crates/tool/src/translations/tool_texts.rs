use std::collections::BTreeMap;

use fixed_decimal::Decimal;
use icu_plurals::{PluralCategory, PluralRules, PluralRulesOptions};
use serde::Serialize;
use serde_json::{Map, Value};

use super::{Message, PluralForms, PreferredLanguages, ToolLanguage, Translation, message};
use crate::Manifest;

/// What a tool's own code says to one person, all in one language.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct ToolTexts {
    /// None in a tool that can't be translated.
    pub language: Option<ToolLanguage>,
    pub name: String,
    pub messages: BTreeMap<String, Message>,
}

impl ToolTexts {
    /// `translation` is that of the language the manifest has for them.
    pub fn new(
        manifest: &Manifest,
        preferred: &PreferredLanguages,
        translation: Option<Translation>,
    ) -> Self {
        ToolTexts {
            language: manifest.language_for(preferred).cloned(),
            name: manifest.name_for(preferred).to_string(),
            messages: translation.unwrap_or_default().messages,
        }
    }

    /// As `translate` of `toolkit/api.js`.
    pub fn translate(&self, key: &str, values: &Map<String, Value>) -> Result<String, String> {
        let message = self
            .messages
            .get(key)
            .ok_or_else(|| format!("translations/ has no message {key}"))?;
        let text = match message {
            Message::Text(text) => text,
            Message::Plural(forms) => {
                let count = values.get("count").ok_or_else(|| {
                    format!("the message {key} has plural forms, so it needs a count")
                })?;
                self.plural_form(forms, count)
            }
        };
        Ok(message::filled(text, |name| values.get(name).map(shown)))
    }

    /// `translate(key, values)`, as code in the sandbox calls it.
    pub(crate) fn answer_translate(&self, args: &[Value]) -> Result<Value, String> {
        let key = args
            .first()
            .and_then(Value::as_str)
            .ok_or("translate(key, values) takes the key of a message")?;
        let no_values = Map::new();
        let values = args.get(1).and_then(Value::as_object);
        Ok(Value::String(
            self.translate(key, values.unwrap_or(&no_values))?,
        ))
    }

    fn plural_form<'a>(&self, forms: &'a PluralForms, count: &Value) -> &'a str {
        let category = self.language.as_ref().and_then(|language| {
            let locale: icu_locale_core::Locale = language.as_str().parse().ok()?;
            let rules = PluralRules::try_new(locale.into(), PluralRulesOptions::default()).ok()?;
            let count: Decimal = shown(count).parse().ok()?;
            Some(rules.category_for(&count))
        });
        let form = match category.unwrap_or(PluralCategory::Other) {
            PluralCategory::Zero => &forms.zero,
            PluralCategory::One => &forms.one,
            PluralCategory::Two => &forms.two,
            PluralCategory::Few => &forms.few,
            PluralCategory::Many => &forms.many,
            PluralCategory::Other => &None,
        };
        form.as_ref().unwrap_or(&forms.other)
    }
}

fn shown(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}
