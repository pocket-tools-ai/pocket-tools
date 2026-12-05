use std::{fs, sync::Arc};

use coding_agent::{FilesError, ToolFiles};
use sandbox::QuickJsSandbox;
use schema::JsonSchemaValidator;

fn tool_files_with(files: &[(&str, &str)]) -> (tempfile::TempDir, ToolFiles) {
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
    let tool_files = ToolFiles::new(
        dir.path().to_path_buf(),
        Arc::new(JsonSchemaValidator::default()),
        Arc::new(QuickJsSandbox::default()),
    );
    (dir, tool_files)
}

#[test]
fn lists_every_file_with_its_size() {
    let (_dir, tool_files) = tool_files_with(&[]);
    let listed = tool_files.list().unwrap();
    let paths: Vec<_> = listed.iter().map(|file| file.path.as_str()).collect();
    assert!(paths.contains(&"app.js"));
    assert!(paths.contains(&"topics/items/ops/add-item/validate.js"));
    assert!(listed.iter().all(|file| file.bytes > 0));
}

#[test]
fn an_edit_replaces_the_one_place_it_names() {
    let (_dir, tool_files) = tool_files_with(&[]);
    tool_files
        .edit("app.js", "const unique = 1;", "const unique = 2;")
        .unwrap();
    assert!(
        tool_files
            .read("app.js")
            .unwrap()
            .contains("const unique = 2;")
    );
}

#[test]
fn an_edit_that_could_land_in_two_places_is_refused() {
    let (_dir, tool_files) = tool_files_with(&[]);
    assert!(matches!(
        tool_files.edit("app.js", "'Compra'", "'Mercat'"),
        Err(FilesError::AmbiguousReplace { count: 2, .. })
    ));
    assert!(matches!(
        tool_files.edit("app.js", "not there", "x"),
        Err(FilesError::NothingToReplace(_))
    ));
}

#[test]
fn files_can_be_created_and_deleted_but_not_overwritten() {
    let (_dir, tool_files) = tool_files_with(&[]);
    tool_files
        .create("pages/about.html", "<h1>Hola</h1>")
        .unwrap();
    assert_eq!(
        tool_files.read("pages/about.html").unwrap(),
        "<h1>Hola</h1>"
    );
    assert!(matches!(
        tool_files.create("app.js", ""),
        Err(FilesError::AlreadyExists(_))
    ));
    tool_files.delete("pages/about.html").unwrap();
    assert!(matches!(
        tool_files.read("pages/about.html"),
        Err(FilesError::Missing(_))
    ));
}

#[test]
fn nothing_outside_the_tool_can_be_touched() {
    let (_dir, tool_files) = tool_files_with(&[]);
    for path in ["../secret", "/etc/passwd", "a/../../b", ""] {
        assert!(
            matches!(tool_files.read(path), Err(FilesError::OutsideTheTool(_))),
            "{path}"
        );
        assert!(
            matches!(
                tool_files.create(path, "x"),
                Err(FilesError::OutsideTheTool(_))
            ),
            "{path}"
        );
    }
}

#[test]
fn a_library_sized_file_is_not_read() {
    let big = "x".repeat(200 * 1024);
    let (_dir, tool_files) = tool_files_with(&[("lib/framework.js", big.as_str())]);
    assert!(matches!(
        tool_files.read("lib/framework.js"),
        Err(FilesError::TooLarge(_))
    ));
}

#[test]
fn a_sound_tool_has_no_problems() {
    let (_dir, tool_files) = tool_files_with(&[]);
    assert_eq!(tool_files.check(), Vec::<String>::new());
}

#[test]
fn check_names_what_is_broken() {
    let (_dir, broken_js) = tool_files_with(&[(
        "topics/items/ops/add-item/validate.js",
        "export function validate( {",
    )]);
    let problems = broken_js.check();
    assert_eq!(problems.len(), 1);
    assert!(problems[0].starts_with("topics/items/ops/add-item/validate.js"));

    let (_dir, broken_schema) = tool_files_with(&[(
        "topics/items/ops/add-item/schema.json",
        r#"{ "type": "no-such-type" }"#,
    )]);
    assert!(broken_schema.check()[0].starts_with("topics/items/ops/add-item/schema.json"));

    let (_dir, wrong_export) = tool_files_with(&[(
        "topics/items/ops/add-item/validate.js",
        "export const validate = 3;",
    )]);
    assert!(wrong_export.check()[0].contains("does not export a function"));

    let (_dir, broken_manifest) = tool_files_with(&[("manifest.json", "{ not json")]);
    assert_eq!(broken_manifest.check().len(), 1);
}
