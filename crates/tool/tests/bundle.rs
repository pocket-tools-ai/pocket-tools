use tool::ToolBundle;

fn bundle_with(files: &[(&str, &str)]) -> ToolBundle {
    let base = [
        (
            "manifest.json",
            r#"{ "name": "Compra", "icon": "icon.svg" }"#,
        ),
        ("icon.svg", "<svg/>"),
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
fn a_bundle_is_named_by_its_files_and_nothing_else() {
    let bundle = bundle_with(&[]);
    assert_eq!(bundle.hash(), bundle_with(&[]).hash());
    let edited = bundle_with(&[("icon.svg", "<svg></svg>")]);
    assert_ne!(edited.hash(), bundle.hash());
    // Its files as a zip are another thing, with another hash.
    assert_ne!(
        tool::BundleHash::of(&bundle.to_zip().unwrap()),
        bundle.hash()
    );
}
