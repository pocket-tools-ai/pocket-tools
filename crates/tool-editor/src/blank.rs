//! The blank tool: what a new one is before anything was asked of it.

use std::collections::BTreeMap;

use include_dir::{Dir, DirEntry, include_dir};
use tool::ToolBundle;

use crate::naming::{SplitFiles, renamed};

/// A name, an icon with the first letter, and a page that shows the name.
static BLANK_TOOL: Dir = include_dir!("$CARGO_MANIFEST_DIR/../../blank-tool");
/// Where the blank tool's icon has the first letter of the tool's name.
const LETTER: &str = "{letter}";
const BLANK_ICON: &str = "icon.svg";

fn collect_files(dir: &Dir, root: &std::path::Path, files: &mut BTreeMap<String, Vec<u8>>) {
    for entry in dir.entries() {
        match entry {
            DirEntry::Dir(inner) => collect_files(inner, root, files),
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

pub fn files_in_embedded_dir(dir: &Dir) -> BTreeMap<String, Vec<u8>> {
    let mut files = BTreeMap::new();
    collect_files(dir, dir.path(), &mut files);
    files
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
    let icon = &files_in_embedded_dir(&BLANK_TOOL)[BLANK_ICON];
    String::from_utf8_lossy(icon).replace(LETTER, &escaped(&letter))
}

/// The files a new tool called `name` begins with.
pub fn blank_tool_files(name: &str) -> ToolBundle {
    let mut files = files_in_embedded_dir(&BLANK_TOOL);
    files.insert(BLANK_ICON.to_string(), letter_icon("").into_bytes());
    let unnamed = ToolBundle::new(files).expect("its paths are plain");
    renamed(&unnamed, "", name).expect("the blank tool has a manifest")
}

/// Whether nothing was made of the tool yet, whatever it was named since.
pub(crate) fn is_blank(files: &ToolBundle) -> bool {
    let made = |files: &ToolBundle| {
        SplitFiles::split_off_manifest_and_icon(files).map(|files| files.other_files)
    };
    made(files).is_ok_and(|rest| Ok(rest) == made(&blank_tool_files("")))
}
