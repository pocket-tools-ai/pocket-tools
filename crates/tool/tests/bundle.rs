use tool::{ProblemKind, ToolBundle, ToolError, notification, rules, ui};

fn bundle_with(files: &[(&str, &str)]) -> ToolBundle {
    let base = [(ui!("icon.svg"), "<svg/>")];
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
    let edited = bundle_with(&[(ui!("icon.svg"), "<svg></svg>")]);
    assert_ne!(edited.hash(), bundle.hash());
    // Its files as a zip are another thing, with another hash.
    assert_ne!(
        tool::BundleHash::of(&bundle.to_zip().unwrap()),
        bundle.hash()
    );
}

#[test]
fn only_what_judges_operations_changes_the_rules() {
    let rule = (rules!("items/topic.json"), r#"{ "private": false }"#);
    let was = bundle_with(&[rule]).rules_hash();
    for other in [
        (ui!("index.html"), "<h1>Hola</h1>"),
        (notification!("items/add-item.js"), "x"),
        ("AGENTS.md", "Notes"),
        ("scenarios.json", "{}"),
    ] {
        assert_eq!(bundle_with(&[rule, other]).rules_hash(), was);
    }
    let private = bundle_with(&[(rules!("items/topic.json"), r#"{ "private": true }"#)]);
    assert_ne!(private.rules_hash(), was);
}

#[test]
fn a_file_no_tool_has_a_place_for_is_a_problem() {
    for path in [
        "index.html",
        "view/index.html",
        "rules/README.md",
        "mcp/x/tool.json",
    ] {
        let Err(ToolError(problems)) = bundle_with(&[(path, "")])
            .made_by_stand_in("the author")
            .compile()
        else {
            panic!("{path} is let through");
        };
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert_eq!(problems[0].file, path);
        assert_eq!(problems[0].kind, ProblemKind::UnexpectedFile);
    }
}
