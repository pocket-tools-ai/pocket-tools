use std::collections::BTreeMap;

use tool::{MANIFEST_PATH, Manifest, Problem, ToolBundle};

use crate::blank::letter_icon;

/// If its icon is the first letter of `from`, it becomes the first letter of `to`.
pub fn renamed(files: &ToolBundle, from: &str, to: &str) -> Result<ToolBundle, Problem> {
    let manifest = files.manifest()?;
    let mut files = files.files().clone();
    if files.get(&manifest.icon).map(Vec::as_slice) == Some(letter_icon(from).as_bytes()) {
        files.insert(manifest.icon.clone(), letter_icon(to).into_bytes());
    }
    Ok(with_manifest(files, &manifest.renamed(to)))
}

/// `files` are a bundle's.
pub(crate) fn with_manifest(
    mut files: BTreeMap<String, Vec<u8>>,
    manifest: &Manifest,
) -> ToolBundle {
    let written = serde_json::to_string_pretty(manifest).expect("a manifest is plain JSON");
    files.insert(
        MANIFEST_PATH.to_string(),
        format!("{written}\n").into_bytes(),
    );
    ToolBundle::new(files).expect("every path came from a bundle")
}

pub(crate) struct SplitFiles {
    pub(crate) manifest_and_icon: BTreeMap<String, Vec<u8>>,
    pub(crate) other_files: BTreeMap<String, Vec<u8>>,
}

impl SplitFiles {
    pub(crate) fn split_off_manifest_and_icon(files: &ToolBundle) -> Result<Self, Problem> {
        let icon = files.manifest()?.icon;
        let (naming, rest) = files
            .files()
            .clone()
            .into_iter()
            .partition(|(path, _)| path == MANIFEST_PATH || *path == icon);
        Ok(SplitFiles {
            manifest_and_icon: naming,
            other_files: rest,
        })
    }
}
