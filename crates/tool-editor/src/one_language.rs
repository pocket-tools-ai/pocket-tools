use tool::{
    MANIFEST_PATH, Manifest, PreferredLanguages, Problem, ToolBundle, ToolLanguage,
    is_a_translation, translation_path,
};

use crate::naming::with_manifest;

/// As if it had been made in the language it has for the person: a tool they start
/// from it has theirs alone, until they ask for another.
pub(crate) fn in_one_language(
    files: &ToolBundle,
    preferred: &PreferredLanguages,
) -> Result<ToolBundle, Problem> {
    let manifest: Manifest = files.manifest()?.in_language_for(preferred);
    let kept = manifest
        .language
        .as_ref()
        .map(translation_path as fn(&ToolLanguage) -> _);
    let mut files = files.files().clone();
    files.retain(|path, _| !is_a_translation(path) || Some(path) == kept.as_ref());
    files.remove(MANIFEST_PATH);
    Ok(with_manifest(files, &manifest))
}
