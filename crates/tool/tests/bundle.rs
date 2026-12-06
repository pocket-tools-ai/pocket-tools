use tool::{BundleError, ToolBundle};

fn bundle_with(files: &[(&str, &str)]) -> ToolBundle {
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
    ];
    ToolBundle::new(
        base.iter()
            .chain(files)
            .map(|(path, contents)| (path.to_string(), contents.as_bytes().to_vec()))
            .collect(),
    )
    .unwrap()
}

#[test]
fn lists_every_file_with_its_size() {
    let listed = bundle_with(&[]).list();
    let paths: Vec<_> = listed.iter().map(|file| file.path.as_str()).collect();
    assert_eq!(paths, ["app.js", "icon.svg", "manifest.json"]);
    assert!(listed.iter().all(|file| file.bytes > 0));
}

#[test]
fn an_edit_replaces_the_one_place_it_names() {
    let mut bundle = bundle_with(&[]);
    bundle
        .edit("app.js", "const unique = 1;", "const unique = 2;")
        .unwrap();
    assert!(bundle.read("app.js").unwrap().contains("const unique = 2;"));
}

#[test]
fn an_edit_that_could_land_in_two_places_is_refused() {
    let mut bundle = bundle_with(&[]);
    assert!(matches!(
        bundle.edit("app.js", "'Compra'", "'Mercat'"),
        Err(BundleError::AmbiguousReplace { count: 2, .. })
    ));
    assert!(matches!(
        bundle.edit("app.js", "not there", "x"),
        Err(BundleError::NothingToReplace(_))
    ));
}

#[test]
fn files_can_be_created_and_deleted_but_not_overwritten() {
    let mut bundle = bundle_with(&[]);
    bundle.create("pages/about.html", "<h1>Hola</h1>").unwrap();
    assert_eq!(bundle.read("pages/about.html").unwrap(), "<h1>Hola</h1>");
    assert!(matches!(
        bundle.create("app.js", ""),
        Err(BundleError::AlreadyExists(_))
    ));
    bundle.delete("pages/about.html").unwrap();
    assert!(matches!(
        bundle.read("pages/about.html"),
        Err(BundleError::Missing(_))
    ));
}

#[test]
fn nothing_outside_the_tool_can_be_touched() {
    let mut bundle = bundle_with(&[]);
    for path in ["../secret", "/etc/passwd", "a/../../b", ""] {
        assert!(
            matches!(bundle.read(path), Err(BundleError::OutsideTheTool(_))),
            "{path}"
        );
        assert!(
            matches!(
                bundle.create(path, "x"),
                Err(BundleError::OutsideTheTool(_))
            ),
            "{path}"
        );
    }
}

#[test]
fn a_library_sized_file_is_not_read() {
    let big = "x".repeat(200 * 1024);
    let bundle = bundle_with(&[("lib/framework.js", big.as_str())]);
    assert!(matches!(
        bundle.read("lib/framework.js"),
        Err(BundleError::TooLargeToRead(_))
    ));
}
