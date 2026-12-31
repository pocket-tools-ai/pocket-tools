use std::collections::{BTreeMap, BTreeSet};

use super::{ToolLanguage, Translation, messages_in_code::unknown_messages};
use crate::{
    Manifest, Name, Problem, ProblemKind,
    bundle::layout::{self, MANIFEST_PATH, translation_path},
    tool_name,
};

/// Every language has all the texts of the one the tool was made in, and no others.
pub(crate) fn translations(
    files: &BTreeMap<String, Vec<u8>>,
    manifest: &Manifest,
    problems: &mut Vec<Problem>,
) -> BTreeMap<ToolLanguage, Translation> {
    let in_files = layout::translation_languages(files, problems);
    let Some(original_language) = &manifest.language else {
        if !in_files.is_empty() || !manifest.translations.is_empty() {
            problems.push(Problem::new(MANIFEST_PATH, ProblemKind::NoOriginalLanguage));
        }
        return BTreeMap::new();
    };
    problems.extend(manifest_problems(manifest, original_language));
    let in_manifest: BTreeSet<&ToolLanguage> = manifest.languages().collect();
    for language in &in_files {
        if !in_manifest.contains(language) {
            let path = translation_path(language);
            problems.push(Problem::new(path, ProblemKind::LanguageNotInManifest));
        }
    }

    let mut translations = BTreeMap::new();
    for language in in_manifest {
        let path = translation_path(language);
        match layout::parse_json::<Translation>(files, &path) {
            Ok(translation) => {
                translations.insert(language.clone(), translation);
            }
            Err(kind) => problems.push(Problem::new(path, kind)),
        }
    }
    let Some(original) = translations.get(original_language) else {
        return translations;
    };
    problems.extend(unknown_messages(files, original));
    let functions = layout::names_of_functions(files);
    for (language, translation) in &translations {
        let titles = function_title_problems(&functions, translation).filter(|kind| {
            // There the definition may have the title already.
            language != original_language || !matches!(kind, ProblemKind::NotTranslated(_))
        });
        let kinds = message_problems(original, translation).chain(titles);
        let path = translation_path(language);
        problems.extend(kinds.map(|kind| Problem::new(&path, kind)));
    }
    translations
}

fn manifest_problems(manifest: &Manifest, original_language: &ToolLanguage) -> Vec<Problem> {
    let mut kinds = Vec::new();
    if manifest.translations.contains_key(original_language) {
        kinds.push(ProblemKind::OriginalTranslated);
    }
    for (language, translation) in &manifest.translations {
        if let Some(name) = &translation.name
            && tool_name(name).as_ref() != Some(name)
        {
            kinds.push(ProblemKind::NotAName);
        }
        let purpose_of = |domain| format!("the purpose of {domain} in {language}");
        kinds.extend(differing_texts(
            &manifest.http_request_domains.keys().collect(),
            &translation.http_request_purposes.keys().collect(),
            purpose_of,
        ));
    }
    let in_manifest = |kind| Problem::new(MANIFEST_PATH, kind);
    kinds.into_iter().map(in_manifest).collect()
}

fn message_problems(
    original: &Translation,
    translation: &Translation,
) -> impl Iterator<Item = ProblemKind> {
    let missing_or_extra = differing_texts(
        &original.messages.keys().collect(),
        &translation.messages.keys().collect(),
        |key| format!("the message {key}"),
    );
    let unlike_the_original = translation.messages.iter().filter_map(|(key, translated)| {
        let message = original.messages.get(key)?;
        if message.is_plural() != translated.is_plural() {
            return Some(ProblemKind::PluralDiffers(key.clone()));
        }
        (message.placeholders() != translated.placeholders())
            .then(|| ProblemKind::PlaceholdersDiffer(key.clone()))
    });
    missing_or_extra.into_iter().chain(unlike_the_original)
}

fn function_title_problems(
    functions: &BTreeSet<Name>,
    translation: &Translation,
) -> impl Iterator<Item = ProblemKind> {
    let missing_or_extra = differing_texts(
        &functions.iter().collect(),
        &translation.function_titles.keys().collect(),
        |name| format!("the title of the function {name}"),
    );
    let unreadable = translation
        .function_titles
        .values()
        .filter(|title| tool_name(title).as_ref() != Some(*title))
        .map(|_| ProblemKind::NotATitle);
    missing_or_extra.into_iter().chain(unreadable)
}

fn differing_texts<T: Ord + Copy>(
    original: &BTreeSet<T>,
    translated: &BTreeSet<T>,
    described: impl Fn(T) -> String,
) -> Vec<ProblemKind> {
    let missing = original
        .difference(translated)
        .map(|text| ProblemKind::NotTranslated(described(*text)));
    let extra = translated
        .difference(original)
        .map(|text| ProblemKind::TranslatesNothing(described(*text)));
    missing.chain(extra).collect()
}
