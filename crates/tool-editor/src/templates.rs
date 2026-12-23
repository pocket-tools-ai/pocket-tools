//! The tools a new one can start as, and the blank one it is before that.
//! The app carries them, so they always match its tool API and reach a
//! coding model that has no network.

use std::collections::BTreeMap;

use include_dir::{Dir, DirEntry, include_dir};
use tool::ToolBundle;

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

/// What a tool is before anything was asked of it: a name, an icon with the first
/// letter, and a page that shows the name. The first change request
/// starts it from one of the others.
const BLANK: &str = "blank";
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
    let blank = blank_as_carried();
    let icon = blank.icon().expect("the blank template has an icon");
    String::from_utf8_lossy(icon).replace(LETTER, &escaped(&letter))
}

fn blank_as_carried() -> ToolBundle {
    let files = files_in(BLANK).expect("the app carries the blank template");
    ToolBundle::new(files).expect("its paths are plain")
}

/// The files a new tool called `name` begins with.
pub fn blank(name: &str) -> ToolBundle {
    blank_as_carried()
        .with_name(name)
        .with_icon(letter_icon(name))
}

/// Whether nothing was made of the tool yet, whatever it was named since.
pub(crate) fn is_blank(files: &ToolBundle) -> bool {
    // Its name and its icon, the first letter of it, are whatever it is called.
    let unnamed = |files: ToolBundle| files.with_name("").with_icon(String::new());
    unnamed(files.clone()) == unnamed(blank_as_carried())
}

/// The files with the tool called `name`. An icon that is the first letter of
/// what it was called becomes the first letter of this.
pub(crate) fn called(files: ToolBundle, name: &str) -> ToolBundle {
    let was = files.manifest().map(|was| letter_icon(&was.name));
    let has_its_letter =
        was.is_some_and(|was| files.icon().map(Vec::as_slice) == Some(was.as_bytes()));
    let files = files.with_name(name);
    if has_its_letter {
        files.with_icon(letter_icon(name))
    } else {
        files
    }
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
