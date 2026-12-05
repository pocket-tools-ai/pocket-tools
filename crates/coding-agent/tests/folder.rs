use std::fs;

use coding_agent::{FolderError, ToolFolder};
use sandbox::QuickJsSandbox;
use schema::JsonSchemaValidator;

fn check(folder: &ToolFolder) -> Vec<String> {
    folder.check(&JsonSchemaValidator::default(), &QuickJsSandbox::default())
}

fn folder_with(files: &[(&str, &str)]) -> (tempfile::TempDir, ToolFolder) {
    let dir = tempfile::tempdir().unwrap();
    let base = [
        (
            "manifest.json",
            r#"{ "name": "Compra", "icon": "icon.svg" }"#,
        ),
        ("icon.svg", "<svg/>"),
        (
            "app.js",
            "const title = 'Compra';\nconst other = 'Compra';\nconst unique = 1;\n",
        ),
        ("topics/items/topic.json", r#"{ "private": false }"#),
        (
            "topics/items/ops/add-item/schema.json",
            r#"{ "type": "object" }"#,
        ),
        (
            "topics/items/ops/add-item/validate.js",
            "export function validate(op) { return true; }",
        ),
    ];
    for (path, contents) in base.iter().chain(files) {
        let file = dir.path().join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, contents).unwrap();
    }
    let folder = ToolFolder::new(dir.path().to_path_buf());
    (dir, folder)
}

#[test]
fn lists_every_file_with_its_size() {
    let (_dir, folder) = folder_with(&[]);
    let listed = folder.list().unwrap();
    let paths: Vec<_> = listed.iter().map(|file| file.path.as_str()).collect();
    assert!(paths.contains(&"app.js"));
    assert!(paths.contains(&"topics/items/ops/add-item/validate.js"));
    assert!(listed.iter().all(|file| file.bytes > 0));
}

#[test]
fn an_edit_replaces_the_one_place_it_names() {
    let (_dir, folder) = folder_with(&[]);
    folder
        .edit("app.js", "const unique = 1;", "const unique = 2;")
        .unwrap();
    assert!(folder.read("app.js").unwrap().contains("const unique = 2;"));
}

#[test]
fn an_edit_that_could_land_in_two_places_is_refused() {
    let (_dir, folder) = folder_with(&[]);
    assert!(matches!(
        folder.edit("app.js", "'Compra'", "'Mercat'"),
        Err(FolderError::AmbiguousReplace { count: 2, .. })
    ));
    assert!(matches!(
        folder.edit("app.js", "not there", "x"),
        Err(FolderError::NothingToReplace(_))
    ));
}

#[test]
fn files_can_be_created_and_deleted_but_not_overwritten() {
    let (_dir, folder) = folder_with(&[]);
    folder.create("pages/about.html", "<h1>Hola</h1>").unwrap();
    assert_eq!(folder.read("pages/about.html").unwrap(), "<h1>Hola</h1>");
    assert!(matches!(
        folder.create("app.js", ""),
        Err(FolderError::AlreadyExists(_))
    ));
    folder.delete("pages/about.html").unwrap();
    assert!(matches!(
        folder.read("pages/about.html"),
        Err(FolderError::Missing(_))
    ));
}

#[test]
fn nothing_outside_the_tool_can_be_touched() {
    let (_dir, folder) = folder_with(&[]);
    for path in ["../secret", "/etc/passwd", "a/../../b", ""] {
        assert!(
            matches!(folder.read(path), Err(FolderError::OutsideTheTool(_))),
            "{path}"
        );
        assert!(
            matches!(
                folder.create(path, "x"),
                Err(FolderError::OutsideTheTool(_))
            ),
            "{path}"
        );
    }
}

#[test]
fn a_library_sized_file_is_not_read() {
    let big = "x".repeat(200 * 1024);
    let (_dir, folder) = folder_with(&[("lib/framework.js", big.as_str())]);
    assert!(matches!(
        folder.read("lib/framework.js"),
        Err(FolderError::TooLarge(_))
    ));
}

#[test]
fn a_sound_tool_has_no_problems() {
    let (_dir, folder) = folder_with(&[]);
    assert_eq!(check(&folder), Vec::<String>::new());
}

#[test]
fn check_names_what_is_broken() {
    let (_dir, broken_js) = folder_with(&[(
        "topics/items/ops/add-item/validate.js",
        "export function validate( {",
    )]);
    let problems = check(&broken_js);
    assert_eq!(problems.len(), 1);
    assert!(problems[0].starts_with("topics/items/ops/add-item/validate.js"));

    let (_dir, broken_schema) = folder_with(&[(
        "topics/items/ops/add-item/schema.json",
        r#"{ "type": "no-such-type" }"#,
    )]);
    assert!(check(&broken_schema)[0].starts_with("topics/items/ops/add-item/schema.json"));

    let (_dir, wrong_export) = folder_with(&[(
        "topics/items/ops/add-item/validate.js",
        "export const validate = 3;",
    )]);
    assert!(check(&wrong_export)[0].contains("does not export a function"));

    let (_dir, broken_manifest) = folder_with(&[("manifest.json", "{ not json")]);
    assert_eq!(check(&broken_manifest).len(), 1);
}
