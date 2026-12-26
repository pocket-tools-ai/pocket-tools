use tool::{ProblemKind, ToolError, testing::TestTool};

#[test]
fn a_bundle_is_named_by_its_files_and_nothing_else() {
    let bundle = TestTool::new().bundle();
    assert_eq!(bundle.hash(), TestTool::new().bundle().hash());
    let edited = TestTool::new().icon("<svg></svg>").bundle();
    assert_ne!(edited.hash(), bundle.hash());
    // Its files as a zip are another thing, with another hash.
    assert_ne!(
        tool::BundleHash::of(&bundle.to_zip().unwrap()),
        bundle.hash()
    );
}

#[test]
fn only_what_judges_operations_changes_the_rules() {
    let list = || TestTool::new().public_topic("items");
    let was = list().bundle().rules_hash();
    for other in [
        list().ui("index.html", "<h1>Hola</h1>"),
        list().notify("items", "add-item", "x"),
        list().file("AGENTS.md", "Notes"),
        list().file("README.md", "What it does"),
        list().scenarios("{}"),
    ] {
        assert_eq!(other.bundle().rules_hash(), was);
    }
    let private = TestTool::new().private_topic("items");
    assert_ne!(private.bundle().rules_hash(), was);
}

#[test]
fn a_file_no_tool_has_a_place_for_is_a_problem() {
    for path in [
        "index.html",
        "view/index.html",
        "rules/README.md",
        "functions/definition.json",
        "functions/x/README.md",
        "external-functions/x.js",
    ] {
        let Err(ToolError(problems)) = TestTool::new()
            .file(path, "")
            .bundle()
            .made_by_fictional_author("the author")
            .compile()
        else {
            panic!("{path} is let through");
        };
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert_eq!(problems[0].file, path);
        assert_eq!(problems[0].kind, ProblemKind::UnexpectedFile);
    }
}
