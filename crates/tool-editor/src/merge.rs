//! A change request brought onto the newest version of its tool: whatever
//! the request changed since the version it was made on goes into the
//! newest one, file by file, and nothing that changed since is undone.

use std::collections::{BTreeMap, BTreeSet};

use tool::{ToolBundle, is_kept_by_the_app};

/// A file the request and the newest version both changed, each its own way.
/// `None` where that side has no such file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Conflict {
    pub path: String,
    pub base: Option<Vec<u8>>,
    pub newest: Option<Vec<u8>>,
    pub request: Option<Vec<u8>>,
}

/// The request on the newest version: the files that merged, and those that
/// conflict, which are as the newest version has them until resolved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Merged {
    pub files: ToolBundle,
    pub conflicts: Vec<Conflict>,
}

/// Brings `request`, made on `base`, onto `newest`. A file only the request
/// changed, added or deleted is taken from it; one it left as it was stays
/// as `newest` has it. One both changed differently is a conflict. The
/// genesis and the earlier rules are left out: they are the app's.
pub fn merge(base: &ToolBundle, newest: &ToolBundle, request: &ToolBundle) -> Merged {
    let (base, newest, request) = (base.files(), newest.files(), request.files());
    let paths: BTreeSet<&String> = base
        .keys()
        .chain(newest.keys())
        .chain(request.keys())
        .collect();
    let mut files = BTreeMap::new();
    let mut conflicts = Vec::new();
    for path in paths.into_iter().filter(|path| !is_kept_by_the_app(path)) {
        let (was, now, asked) = (base.get(path), newest.get(path), request.get(path));
        let kept = if asked == was || asked == now {
            now
        } else if now == was {
            asked
        } else {
            conflicts.push(Conflict {
                path: path.clone(),
                base: was.cloned(),
                newest: now.cloned(),
                request: asked.cloned(),
            });
            now
        };
        if let Some(contents) = kept {
            files.insert(path.clone(), contents.clone());
        }
    }
    Merged {
        files: ToolBundle::new(files).expect("every path came from a bundle"),
        conflicts,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bundle(files: &[(&str, &str)]) -> ToolBundle {
        ToolBundle::new(
            files
                .iter()
                .map(|(path, contents)| (path.to_string(), contents.as_bytes().to_vec()))
                .collect(),
        )
        .unwrap()
    }

    #[test]
    fn what_each_side_changed_alone_is_kept() {
        let base = bundle(&[
            ("view/ui/manifest.json", "Compra"),
            ("view/ui/index.html", "Hola"),
            ("view/ui/old.js", "x"),
        ]);
        // Since then the tool was renamed.
        let newest = bundle(&[
            ("view/ui/manifest.json", "Compra i sopar"),
            ("view/ui/index.html", "Hola"),
            ("view/ui/old.js", "x"),
        ]);
        // The request changed the page, added a file and dropped another.
        let request = bundle(&[
            ("view/ui/manifest.json", "Compra"),
            ("view/ui/index.html", "Bon dia"),
            ("view/ui/new.js", "y"),
        ]);
        let merged = merge(&base, &newest, &request);
        assert!(merged.conflicts.is_empty());
        assert_eq!(
            merged.files,
            bundle(&[
                ("view/ui/manifest.json", "Compra i sopar"),
                ("view/ui/index.html", "Bon dia"),
                ("view/ui/new.js", "y")
            ])
        );
    }

    #[test]
    fn a_request_on_the_newest_version_is_itself() {
        let base = bundle(&[("view/ui/index.html", "Hola")]);
        let request = bundle(&[("view/ui/index.html", "Bon dia")]);
        let merged = merge(&base, &base, &request);
        assert_eq!(merged.files, request);
        assert!(merged.conflicts.is_empty());
    }

    #[test]
    fn a_file_both_changed_differently_conflicts_and_stays_as_it_is_now() {
        let base = bundle(&[("view/ui/index.html", "Hola"), ("view/ui/app.js", "a")]);
        let newest = bundle(&[("view/ui/index.html", "Hola!"), ("view/ui/app.js", "b")]);
        // The same change on both sides is no conflict; a deletion against a
        // change is one.
        let request = bundle(&[("view/ui/index.html", "Hola!")]);
        let merged = merge(&base, &newest, &request);
        assert_eq!(merged.files, newest);
        assert_eq!(
            merged.conflicts,
            vec![Conflict {
                path: "view/ui/app.js".to_string(),
                base: Some(b"a".to_vec()),
                newest: Some(b"b".to_vec()),
                request: None,
            }]
        );
    }

    #[test]
    fn the_apps_own_files_are_left_out() {
        let base = bundle(&[("view/ui/index.html", "Hola"), ("genesis.json", "g")]);
        let newest = bundle(&[
            ("view/ui/index.html", "Hola"),
            ("genesis.json", "g"),
            ("history/r/topics/a", "1"),
        ]);
        let request = bundle(&[("view/ui/index.html", "Hola"), ("genesis.json", "other")]);
        let merged = merge(&base, &newest, &request);
        assert_eq!(merged.files, bundle(&[("view/ui/index.html", "Hola")]));
    }
}
