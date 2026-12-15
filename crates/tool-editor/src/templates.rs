//! The tools a new one can start as. The app carries them, so they always
//! match its tool API and reach a coding model that has no network.

use std::collections::BTreeMap;

use include_dir::{Dir, DirEntry, include_dir};

static TEMPLATES: Dir = include_dir!("$CARGO_MANIFEST_DIR/../../templates");

/// Every template's name, oldest first. `start_from_template`'s description
/// says what each suits.
pub const TEMPLATE_NAMES: [&str; 3] = ["app", "game", "page"];

fn gather(dir: &Dir, root: &std::path::Path, files: &mut BTreeMap<String, Vec<u8>>) {
    for entry in dir.entries() {
        match entry {
            DirEntry::Dir(inner) => gather(inner, root, files),
            DirEntry::File(file) => {
                let path = file
                    .path()
                    .strip_prefix(root)
                    .expect("it is under its root");
                files.insert(
                    path.to_string_lossy().replace('\\', "/"),
                    file.contents().to_vec(),
                );
            }
        }
    }
}

/// Every file of the template called `name`.
pub fn template(name: &str) -> Option<BTreeMap<String, Vec<u8>>> {
    if !TEMPLATE_NAMES.contains(&name) {
        return None;
    }
    let dir = TEMPLATES.get_dir(name)?;
    let mut files = BTreeMap::new();
    gather(dir, dir.path(), &mut files);
    Some(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_folder_of_templates_is_offered() {
        let mut folders: Vec<&str> = TEMPLATES
            .dirs()
            .map(|dir| dir.path().to_str().unwrap())
            .collect();
        folders.sort_unstable();
        assert_eq!(folders, TEMPLATE_NAMES);
    }
}
