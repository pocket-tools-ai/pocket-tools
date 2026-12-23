use std::collections::BTreeMap;

use tool::{BundleEntry, BundleError, ProblemKind, ToolBundle, ToolError};

fn bundle_with(files: &[(&str, &str)]) -> ToolBundle {
    let base = [
        (
            "view/ui/manifest.json",
            r#"{ "name": "Compra", "icon": "icon.svg" }"#,
        ),
        ("view/ui/icon.svg", "<svg/>"),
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
    let edited = bundle_with(&[("view/ui/icon.svg", "<svg></svg>")]);
    assert_ne!(edited.hash(), bundle.hash());
    // Its files as a zip are another thing, with another hash.
    assert_ne!(
        tool::BundleHash::of(&bundle.to_zip().unwrap()),
        bundle.hash()
    );
}

#[test]
fn each_part_has_a_hash_only_its_own_files_change() {
    let rule = ("rules/topics/items/topic.json", r#"{ "private": false }"#);
    let was = bundle_with(&[rule]).parts();

    let looks = bundle_with(&[rule, ("view/ui/index.html", "<h1>Hola</h1>")]).parts();
    assert_eq!((looks.rules, looks.mcp), (was.rules, was.mcp));
    assert_ne!(looks.view, was.view);

    let rules = bundle_with(&[("rules/topics/items/topic.json", r#"{ "private": true }"#)]).parts();
    assert_eq!((rules.view, rules.mcp), (was.view, was.mcp));
    assert_ne!(rules.rules, was.rules);
}

#[test]
fn a_bundle_names_its_three_parts_and_each_earlier_set_of_rules() {
    let first = bundle_with(&[("rules/topics/items/topic.json", r#"{ "private": false }"#)])
        .made_by_stand_in("the author");
    let first_rules = first.parts().rules;
    let next = bundle_with(&[]).as_version_after(&first.compile().unwrap());

    let entries = next.entries();

    let earlier = format!("history/{first_rules}");
    let names: Vec<&str> = entries.keys().copied().collect();
    assert_eq!(names, ["genesis.json", &earlier, "mcp", "rules", "view"]);
    assert!(matches!(entries["genesis.json"], BundleEntry::File(_)));
    assert_eq!(entries["rules"], BundleEntry::Collection(BTreeMap::new()));
    let BundleEntry::Collection(rules) = &entries[earlier.as_str()] else {
        panic!("earlier rules are a collection");
    };
    assert_eq!(
        rules.keys().collect::<Vec<_>>(),
        [&"topics/items/topic.json"]
    );
}

#[test]
fn no_file_takes_the_name_of_a_part() {
    let named = |name: &str| ToolBundle::new(BTreeMap::from([(name.to_string(), Vec::new())]));
    assert!(matches!(named("view"), Err(BundleError::NamedAsAFolder(_))));
    assert!(named("view/ui/view").is_ok());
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
