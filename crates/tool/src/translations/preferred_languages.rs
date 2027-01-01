use serde::{Deserialize, Serialize};

/// What the person reads, the one they prefer first, as their device says it:
/// `["ca-ES", "en"]`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(transparent)]
#[specta(transparent)]
pub struct PreferredLanguages(Vec<String>);

impl<T: Into<String>> FromIterator<T> for PreferredLanguages {
    fn from_iter<I: IntoIterator<Item = T>>(languages: I) -> Self {
        PreferredLanguages(languages.into_iter().map(Into::into).collect())
    }
}

impl PreferredLanguages {
    pub fn iter(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(String::as_str)
    }
}
