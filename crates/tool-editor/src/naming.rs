//! What a tool is called, and the icon that is the first letter of it until
//! the tool gets another.

use std::collections::BTreeMap;

use tool::{MANIFEST_PATH, Manifest, Problem, ToolBundle};

use crate::templates::letter_icon;

/// The files of the tool called `from`, called `to`. If its icon is the first
/// letter of `from`, it becomes the first letter of `to`.
pub fn renamed(files: &ToolBundle, from: &str, to: &str) -> Result<ToolBundle, Problem> {
    let manifest = files.manifest()?;
    let mut files = files.files().clone();
    if files.get(&manifest.icon).map(Vec::as_slice) == Some(letter_icon(from).as_bytes()) {
        files.insert(manifest.icon.clone(), letter_icon(to).into_bytes());
    }
    let called = Manifest {
        name: to.to_string(),
        ..manifest
    };
    let written = serde_json::to_string_pretty(&called).expect("a manifest is plain JSON");
    files.insert(
        MANIFEST_PATH.to_string(),
        format!("{written}\n").into_bytes(),
    );
    Ok(ToolBundle::new(files).expect("every path came from a bundle"))
}

/// The manifest and the icon it names, apart from everything else the tool is.
pub(crate) struct Naming {
    pub(crate) naming: BTreeMap<String, Vec<u8>>,
    pub(crate) rest: BTreeMap<String, Vec<u8>>,
}

impl Naming {
    pub(crate) fn of(files: &ToolBundle) -> Result<Self, Problem> {
        let icon = files.manifest()?.icon;
        let (naming, rest) = files
            .files()
            .clone()
            .into_iter()
            .partition(|(path, _)| path == MANIFEST_PATH || *path == icon);
        Ok(Naming { naming, rest })
    }
}
