//! A tool's files changed as text, the way the coding model changes them:
//! one whole file, or one place in one, at a path among the tool's own.

use std::collections::BTreeMap;

use tool::{ToolBundle, is_kept_by_the_app};

/// Larger files are libraries nobody should read or rewrite line by line.
const MAX_READABLE_BYTES: usize = 100 * 1024;

#[derive(thiserror::Error, Debug, PartialEq, Eq)]
pub enum TextError {
    #[error("{0} is kept by the app: it can't be read or changed")]
    KeptByTheApp(String),
    #[error("{0} is not a path inside the tool")]
    OutsideTheTool(String),
    #[error("{0} does not exist")]
    Missing(String),
    #[error("{0} is too large to read: it is a library, leave it as it is")]
    TooLargeToRead(String),
    #[error("{0} is not text")]
    NotText(String),
    #[error("the text to replace does not appear in {0}")]
    NothingToReplace(String),
    #[error(
        "the text to replace appears {count} times in {path}: include more of what surrounds it"
    )]
    AmbiguousReplace { path: String, count: usize },
}

// Only `parse` makes one, so a file it names can be put in a bundle, and is
// never one the app writes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct OwnPath(String);

impl OwnPath {
    pub(crate) fn parse(path: &str) -> Result<Self, TextError> {
        if is_kept_by_the_app(path) {
            return Err(TextError::KeptByTheApp(path.to_string()));
        }
        if !tool::is_plain_relative_path(path) {
            return Err(TextError::OutsideTheTool(path.to_string()));
        }
        Ok(OwnPath(path.to_string()))
    }
}

fn existing<'a>(files: &'a ToolBundle, path: &OwnPath) -> Result<&'a Vec<u8>, TextError> {
    let contents = files.files().get(&path.0);
    contents.ok_or_else(|| TextError::Missing(path.0.clone()))
}

fn changed(files: &ToolBundle, change: impl FnOnce(&mut BTreeMap<String, Vec<u8>>)) -> ToolBundle {
    let mut files = files.files().clone();
    change(&mut files);
    ToolBundle::new(files).expect("an own path is inside the tool")
}

pub(crate) fn read(files: &ToolBundle, path: &OwnPath) -> Result<String, TextError> {
    let contents = existing(files, path)?;
    if contents.len() > MAX_READABLE_BYTES {
        return Err(TextError::TooLargeToRead(path.0.clone()));
    }
    String::from_utf8(contents.clone()).map_err(|_| TextError::NotText(path.0.clone()))
}

/// The file is written whether it is new or replaces one.
pub(crate) fn written(files: &ToolBundle, path: &OwnPath, contents: &str) -> ToolBundle {
    changed(files, |files| {
        files.insert(path.0.clone(), contents.as_bytes().to_vec());
    })
}

/// Replaces the one place where `old` appears, so an edit can never land
/// somewhere its author did not look at.
pub(crate) fn edited(
    files: &ToolBundle,
    path: &OwnPath,
    old: &str,
    new: &str,
) -> Result<ToolBundle, TextError> {
    let contents = read(files, path)?;
    match contents.matches(old).count() {
        0 => Err(TextError::NothingToReplace(path.0.clone())),
        1 => Ok(written(files, path, &contents.replacen(old, new, 1))),
        count => Err(TextError::AmbiguousReplace {
            path: path.0.clone(),
            count,
        }),
    }
}

pub(crate) fn deleted(files: &ToolBundle, path: &OwnPath) -> Result<ToolBundle, TextError> {
    existing(files, path)?;
    Ok(changed(files, |files| {
        files.remove(&path.0);
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bundle_with(files: &[(&str, &str)]) -> ToolBundle {
        let app = (
            "view/ui/app.js",
            "const title = 'Compra';\nconst other = 'Compra';\nconst unique = 1;\n",
        );
        ToolBundle::new(
            std::iter::once(&app)
                .chain(files)
                .map(|(path, contents)| (path.to_string(), contents.as_bytes().to_vec()))
                .collect(),
        )
        .unwrap()
    }

    fn own(path: &str) -> OwnPath {
        OwnPath::parse(path).unwrap()
    }

    #[test]
    fn an_edit_replaces_the_one_place_it_names() {
        let edited = edited(
            &bundle_with(&[]),
            &own("view/ui/app.js"),
            "const unique = 1;",
            "const unique = 2;",
        );
        let edited = read(&edited.unwrap(), &own("view/ui/app.js")).unwrap();
        assert!(edited.contains("const unique = 2;"));
    }

    #[test]
    fn an_edit_that_could_land_in_two_places_is_refused() {
        let bundle = bundle_with(&[]);
        assert!(matches!(
            edited(&bundle, &own("view/ui/app.js"), "'Compra'", "'Mercat'"),
            Err(TextError::AmbiguousReplace { count: 2, .. })
        ));
        assert!(matches!(
            edited(&bundle, &own("view/ui/app.js"), "not there", "x"),
            Err(TextError::NothingToReplace(_))
        ));
    }

    #[test]
    fn files_can_be_written_and_deleted() {
        let about = own("pages/about.html");
        let bundle = written(&bundle_with(&[]), &about, "<h1>Hola</h1>");
        assert_eq!(read(&bundle, &about).unwrap(), "<h1>Hola</h1>");
        let bundle = deleted(&bundle, &about).unwrap();
        assert_eq!(
            read(&bundle, &about),
            Err(TextError::Missing("pages/about.html".to_string()))
        );
    }

    #[test]
    fn nothing_outside_the_tool_can_be_touched() {
        for path in ["../secret", "/etc/passwd", "a/../../b", ""] {
            assert_eq!(
                OwnPath::parse(path),
                Err(TextError::OutsideTheTool(path.to_string())),
                "{path}"
            );
        }
    }

    #[test]
    fn nothing_the_app_keeps_can_be_touched() {
        for path in ["genesis.json", "history/abc/topics/items/topic.json"] {
            assert_eq!(
                OwnPath::parse(path),
                Err(TextError::KeptByTheApp(path.to_string())),
                "{path}"
            );
        }
    }

    #[test]
    fn a_library_sized_file_is_not_read() {
        let big = "x".repeat(200 * 1024);
        let bundle = bundle_with(&[("view/ui/lib/framework.js", big.as_str())]);
        assert_eq!(
            read(&bundle, &own("view/ui/lib/framework.js")),
            Err(TextError::TooLargeToRead(
                "view/ui/lib/framework.js".to_string()
            ))
        );
    }
}
