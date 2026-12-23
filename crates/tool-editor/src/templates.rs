//! The tools a new one can start as, and the blank one it is before that.
//! The app carries them, so they always match its tool API and reach a
//! coding model that has no network.

use std::collections::BTreeMap;

use include_dir::{Dir, DirEntry, include_dir};
use tool::{MANIFEST_PATH, Manifest, ToolBundle};

static TEMPLATES: Dir = include_dir!("$CARGO_MANIFEST_DIR/../../templates");

/// What a tool can be started as. The coding agent's `start_from_template`
/// says what each suits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum Template {
    App,
    Game,
    Page,
}

impl Template {
    pub const ALL: [Template; 3] = [Template::App, Template::Game, Template::Page];

    pub(crate) fn folder(self) -> &'static str {
        match self {
            Template::App => "app",
            Template::Game => "game",
            Template::Page => "page",
        }
    }

    pub fn files(self) -> BTreeMap<String, Vec<u8>> {
        files_in(self.folder()).expect("the app carries every template")
    }
}

/// What a tool is before anything was asked of it: a name, an icon with its
/// first letter, and a page that shows the name. The first change request
/// starts it from one of the others.
const BLANK: &str = "blank";
const ICON: &str = "icon.svg";
const ICON_PATH: &str = "view/ui/icon.svg";
/// The files that say what the tool is called, which starting from a
/// template keeps.
pub(crate) const NAMING: [&str; 2] = [MANIFEST_PATH, ICON_PATH];
/// Where the blank template's icon has the first letter of the tool's name.
const LETTER: &str = "{letter}";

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

fn files_in(folder: &str) -> Option<BTreeMap<String, Vec<u8>>> {
    let dir = TEMPLATES.get_dir(folder)?;
    let mut files = BTreeMap::new();
    gather(dir, dir.path(), &mut files);
    Some(files)
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// The blank tool's icon for a tool called `name`.
pub(crate) fn letter_icon(name: &str) -> String {
    let letter: String = name
        .trim()
        .chars()
        .take(1)
        .flat_map(char::to_uppercase)
        .collect();
    let blank = files_in(BLANK).expect("the app carries the blank template");
    String::from_utf8_lossy(&blank[ICON_PATH]).replace(LETTER, &escaped(&letter))
}

pub(crate) fn manifest_file(manifest: &Manifest) -> Vec<u8> {
    let written = serde_json::to_string_pretty(manifest).expect("a manifest is plain JSON");
    format!("{written}\n").into_bytes()
}

/// The files a new tool called `name` begins with.
pub fn blank(name: &str) -> ToolBundle {
    let mut files = files_in(BLANK).expect("the app carries the blank template");
    let manifest = Manifest {
        name: name.to_string(),
        icon: ICON.to_string(),
    };
    files.insert(MANIFEST_PATH.to_string(), manifest_file(&manifest));
    files.insert(ICON_PATH.to_string(), letter_icon(name).into_bytes());
    ToolBundle::new(files).expect("its paths are plain")
}

/// Whether nothing was made of the tool yet, whatever it was named since.
pub(crate) fn is_blank(files: &ToolBundle) -> bool {
    let made = |files: &ToolBundle| -> Vec<(String, Vec<u8>)> {
        files
            .files()
            .iter()
            .filter(|(path, _)| !NAMING.contains(&path.as_str()))
            .map(|(path, contents)| (path.clone(), contents.clone()))
            .collect()
    };
    made(files) == made(&blank(""))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_folder_of_templates_is_offered_or_the_blank_one() {
        let mut folders: Vec<&str> = TEMPLATES
            .dirs()
            .map(|dir| dir.path().to_str().unwrap())
            .filter(|folder| *folder != BLANK)
            .collect();
        folders.sort_unstable();
        let offered: Vec<&str> = Template::ALL
            .iter()
            .map(|template| template.folder())
            .collect();
        assert_eq!(folders, offered);
    }
}
