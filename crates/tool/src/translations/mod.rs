mod message;
mod messages_in_code;
mod preferred_languages;
mod read;
mod tool_language;
mod tool_texts;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub use message::{Message, PluralForms};
pub use preferred_languages::PreferredLanguages;
pub(crate) use read::translations;
pub use tool_language::{NotAToolLanguage, ToolLanguage};
pub use tool_texts::ToolTexts;

use crate::{ExternalDomain, ExternalDomainPurpose, Name};

/// What `manifest.json` says, in another language. It is in the manifest too
/// because that is all that is read of a tool to list it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ManifestTranslation {
    /// None once the person renames the tool, until somebody translates the
    /// new name: everyone reads that one meanwhile.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub external_domain_purposes: BTreeMap<ExternalDomain, ExternalDomainPurpose>,
}

/// A `translations/<language>.json`: the rest of the tool's texts in one language.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Translation {
    #[serde(default)]
    pub messages: BTreeMap<String, Message>,
    /// By the name of each query and mutation with a definition, of the tool's
    /// own and of those it calls.
    /// Their definitions stay as they are in every language: two tools meet
    /// only on one that is word for word the same. So one copied from a tool
    /// in another language is titled here in the original one too.
    #[serde(default)]
    pub definition_titles: BTreeMap<Name, String>,
}
