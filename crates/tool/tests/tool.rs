use tool::{
    BundleError, GroupOp, Problem, ProblemKind, Tool, ToolBundle, ToolError, ToolToRepair,
    testing::TestTool,
};

const MAX_UNPACKED_BYTES: u64 = 1024 * 1024;

fn read(tool: TestTool) -> Result<Tool, ToolError> {
    tool.bundle()
        .made_by_fictional_author("the author")
        .compile()
}

fn problems(read: Result<Tool, ToolError>) -> Vec<Problem> {
    match read {
        Ok(_) => panic!("broken files were read as a tool"),
        Err(ToolError(problems)) => problems,
    }
}

fn kinds(read: Result<Tool, ToolError>) -> Vec<ProblemKind> {
    problems(read)
        .into_iter()
        .map(|problem| problem.kind)
        .collect()
}

fn word_list() -> TestTool {
    TestTool::new()
        .ui("index.html", "<!doctype html><title>Paraules</title>")
        .public_topic("words")
        .op(
            "words",
            "add-word",
            r#"{ "type": "object", "required": ["word"] }"#,
            "export function validate(op) { return op.payload.word.length > 0; }",
        )
        .notify(
            "words",
            "add-word",
            "export function notify(op) { return { title: 'Paraules', body: op.payload.word }; }",
        )
}

#[test]
fn reads_topic_types_and_op_types() {
    let tool = read(word_list()).unwrap();

    let words = &tool.topic_types["words"];
    assert!(!words.private);
    let add_word = &words.op_types["add-word"];
    assert!(add_word.notify.is_some());
    assert!(tool.icon().as_str().starts_with("<svg"));
}

#[test]
fn reads_short_lived_message_types() {
    let tool = read(word_list().ephemeral(
        "words",
        "typing",
        r#"{ "type": "object", "required": ["word"] }"#,
    ))
    .unwrap();
    assert_eq!(
        tool.ephemeral_schema(&tool.rules_hash(), "words", "typing")
            .unwrap()
            .json()["required"][0],
        "word"
    );
    assert!(
        tool.ephemeral_schema(&tool.rules_hash(), "words", "cursor")
            .is_err()
    );

    let with_script = read(word_list().file(
        "rules/topics/words/ephemeral/typing/validate.js",
        "export function validate() { return true; }",
    ));
    assert!(kinds(with_script).contains(&ProblemKind::UnexpectedFile));
}

#[test]
fn a_page_needs_no_topic_types() {
    let page = TestTool::new().ui("index.html", "<h1>Hola</h1>");
    assert!(read(page).unwrap().topic_types.is_empty());
}

#[test]
fn changing_the_look_keeps_the_network() {
    let original = read(word_list()).unwrap();
    let restyled = read(word_list().ui("style.css", "h1 { color: red }")).unwrap();
    assert_eq!(original.id(), restyled.id());
}

#[test]
fn changing_the_rules_changes_the_network() {
    let original = read(word_list()).unwrap();
    let stricter = read(word_list().validate(
        "words",
        "add-word",
        "export function validate(op) { return op.payload.word.length > 2; }",
    ))
    .unwrap();
    let made_private = read(word_list().private_topic("words")).unwrap();
    let with_notify_removed = read(word_list().without("notifications/words/add-word.js")).unwrap();
    assert_ne!(original.id(), stricter.id());
    assert_ne!(original.id(), made_private.id());
    assert_eq!(original.id(), with_notify_removed.id());
}

#[test]
fn a_zip_round_trips_and_is_reproducible() {
    let bundle = word_list().bundle().made_by_fictional_author("the author");
    let zip = bundle.to_zip().unwrap();
    assert_eq!(zip, bundle.to_zip().unwrap());
    let reopened = ToolBundle::from_zip(&zip, MAX_UNPACKED_BYTES).unwrap();
    assert_eq!(reopened, bundle);
    assert_eq!(
        reopened.compile().unwrap().id(),
        bundle.clone().compile().unwrap().id()
    );
}

#[test]
fn a_tool_gives_back_its_bundle() {
    let bundle = word_list().bundle().made_by_fictional_author("the author");
    assert_eq!(bundle.clone().compile().unwrap().bundle(), &bundle);
}

#[test]
fn an_oversized_zip_is_refused() {
    let big = word_list().file("big.txt", &"a".repeat(4096));
    let zip = big.bundle().to_zip().unwrap();
    assert!(matches!(
        ToolBundle::from_zip(&zip, 2048),
        Err(BundleError::TooLarge(2048))
    ));
}

#[test]
fn every_problem_is_named_at_once_with_where_it_is() {
    let files = word_list().without("icon.svg");
    let files = files.without("rules/topics/words/ops/add-word/validate.js");
    let files = files.file("rules/topics/words/stray.txt", "hola");
    let mut found: Vec<(String, ProblemKind)> = problems(read(files))
        .into_iter()
        .map(|problem| (problem.file, problem.kind))
        .collect();
    found.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(
        found,
        [
            (
                "manifest.json".to_string(),
                ProblemKind::MissingIcon("icon.svg".to_string())
            ),
            (
                "rules/topics/words/ops/add-word".to_string(),
                ProblemKind::IncompleteOpType
            ),
            (
                "rules/topics/words/stray.txt".to_string(),
                ProblemKind::UnexpectedFile
            ),
        ]
    );
}

#[test]
fn an_op_type_needs_schema_and_validate() {
    let files = word_list().without("rules/topics/words/ops/add-word/validate.js");
    assert!(kinds(read(files)).contains(&ProblemKind::IncompleteOpType));
}

#[test]
fn a_topic_type_needs_its_config() {
    let files = word_list().without("rules/topics/words/topic.json");
    assert!(problems(read(files)).contains(&Problem {
        file: "rules/topics/words/topic.json".to_string(),
        kind: ProblemKind::MissingFile,
    }));
}

#[test]
fn group_ops_can_be_notified_but_not_redefined() {
    let private = word_list().private_topic("words");
    let notified = private.clone().notify(
        "words",
        "add-member",
        "export function notify() { return { title: 'Paraules', body: 'Nova persona' }; }",
    );
    let tool = read(notified).unwrap();
    assert!(
        tool.topic_types["words"]
            .group_notify
            .contains_key(&GroupOp::AddMember)
    );

    let redefined = private.schema("words", "add-member", "{}");
    assert!(kinds(read(redefined)).contains(&ProblemKind::GroupOpRedefined));
}

#[test]
fn group_ops_do_not_belong_in_public_topics() {
    let files = word_list().notify(
        "words",
        "add-member",
        "export function notify() { return null; }",
    );
    assert!(kinds(read(files)).contains(&ProblemKind::GroupOpInPublicTopic));
}

#[test]
fn stray_files_under_topics_are_refused() {
    let files = word_list().file("rules/topics/words/notes.txt", "hola");
    assert!(kinds(read(files)).contains(&ProblemKind::UnexpectedFile));
}

#[test]
fn paths_cannot_leave_the_tool() {
    let files = word_list().file("../outside.txt", "hola");
    assert!(matches!(
        ToolBundle::new(files.files()),
        Err(BundleError::OutsideTheTool(_))
    ));
}

#[test]
fn the_icon_must_be_among_the_files() {
    let files = word_list().without("icon.svg");
    assert!(kinds(read(files)).contains(&ProblemKind::MissingIcon("icon.svg".to_string())));
}

#[test]
fn the_icon_is_beside_the_manifest_and_not_the_pages() {
    let manifest = r#"{ "name": "Paraules", "icon": "ui/icon.svg" }"#;
    let inside = word_list()
        .without("icon.svg")
        .ui("icon.svg", "<svg/>")
        .file("manifest.json", manifest);
    let missing = ProblemKind::MissingIcon("ui/icon.svg".to_string());
    assert_eq!(kinds(read(inside)), [missing]);
    assert!(read(word_list()).unwrap().ui_file("icon.svg").is_none());
}

#[test]
fn a_tool_is_called_something_that_can_be_read() {
    assert_eq!(
        read(word_list().name("Paraules")).unwrap().name(),
        "Paraules"
    );
    for name in ["", " Paraules", "Para\u{200b}ules"] {
        let refused = read(word_list().name(name));
        assert_eq!(kinds(refused), [ProblemKind::NotAName], "{name:?}");
    }
}

#[test]
fn the_icon_is_an_svg() {
    let picture = word_list().icon(b"\x89PNG\r\n");
    assert_eq!(kinds(read(picture)), [ProblemKind::NotUtf8]);
    let page = word_list().icon("<h1>Hola</h1>");
    assert_eq!(kinds(read(page)), [ProblemKind::NotAnSvg]);
}

#[test]
fn a_tool_says_what_its_page_is_made_of_and_nothing_else() {
    let tool = read(word_list()).unwrap();
    assert!(tool.ui_file("index.html").is_some());
    assert!(tool.ui_file("nope.js").is_none());
    assert!(tool.ui_file("genesis.json").is_none());
}

#[test]
fn rules_that_cannot_run_are_each_named() {
    let files = word_list()
        .schema("words", "add-word", r#"{ "type": "no-such-type" }"#)
        .validate(
            "words",
            "add-word",
            "export function check() { return true; }",
        );
    let problems = problems(read(files));
    let files: Vec<&str> = problems
        .iter()
        .map(|problem| problem.file.as_str())
        .collect();
    assert_eq!(
        files,
        [
            "rules/topics/words/ops/add-word/schema.json",
            "rules/topics/words/ops/add-word/validate.js"
        ]
    );
    assert!(matches!(
        problems[0].kind,
        tool::ProblemKind::InvalidSchema(_)
    ));
    assert_eq!(
        problems[1].kind,
        tool::ProblemKind::NotExported("validate".to_string())
    );
}

#[test]
fn a_notification_is_for_an_operation_type_the_rules_have() {
    let files = word_list().notify(
        "words",
        "remove-word",
        "export function notify() { return null; }",
    );
    assert_eq!(
        problems(read(files)),
        [Problem {
            file: "notifications/words/remove-word.js".to_string(),
            kind: ProblemKind::NotifiesNothing,
        }]
    );
}

mod queries_and_mutations {
    use serde_json::json;
    use tool::{
        Problem, ProblemKind, ToolError,
        testing::{TestTool, definition},
    };

    const QUERY: &str = "export function query() { return {}; }";
    const MUTATION: &str = "export function mutate() { return {}; }";

    fn reads() -> serde_json::Value {
        definition("ask", json!({ "readOnlyHint": true }))
    }

    fn problem(tool: TestTool) -> Problem {
        let Err(ToolError(mut problems)) = tool
            .bundle()
            .made_by_fictional_author("the author")
            .compile()
        else {
            panic!("it compiles");
        };
        assert_eq!(problems.len(), 1, "{problems:?}");
        problems.remove(0)
    }

    #[test]
    fn a_query_calls_the_one_another_tool_has() {
        let meals = TestTool::new()
            .exported_query("planned-meals", &reads(), QUERY)
            .compile();
        let list = TestTool::new()
            .query("suggested", QUERY)
            .external_query("queries/suggested", "meals", &reads())
            .compile();

        let (file, external) = list.external_definitions().next().unwrap();
        assert_eq!(file, "queries/suggested/external-queries/meals.json");
        let query = meals.exported_query(&external.hash).unwrap();
        assert_eq!(query.definition(), external);
        assert!(!list.answers_other_tools(&external.hash));
    }

    #[test]
    fn only_what_it_exports_is_for_other_tools() {
        let asks = TestTool::new()
            .query("ask", QUERY)
            .file("queries/ask/definition.json", reads().to_string());
        let internal = asks.clone().compile();
        let hash = internal.queries()["ask"].definition().hash;
        assert!(!internal.answers_other_tools(&hash));
        assert_eq!(internal.exported_definitions().count(), 0);
        assert_eq!(internal.own_definitions().count(), 1);

        let manifest = r#"{ "name": "Eina", "icon": "icon.svg", "exportedQueries": ["ask"] }"#;
        let exported = asks.file("manifest.json", manifest).compile();
        assert!(exported.answers_other_tools(&hash));
        let manifest = manifest.replace("ask", "other");
        let nothing = problem(TestTool::new().file("manifest.json", manifest));
        assert_eq!(nothing.file, "manifest.json");
        assert_eq!(
            nothing.kind,
            ProblemKind::ExportsNothing("queries/other".to_string())
        );
    }

    #[test]
    fn each_has_its_code_and_its_definition() {
        for file in ["queries/ask/index.js", "queries/ask/definition.json"] {
            let found = problem(TestTool::new().query("ask", QUERY).without(file));
            assert_eq!(found.file, file);
            assert_eq!(found.kind, ProblemKind::MissingFile);
        }
    }

    #[test]
    fn what_is_wrong_with_a_definition_is_told_once_where_it_is() {
        let mut untitled = reads();
        untitled["title"] = json!("");
        let asks = TestTool::new().query("ask", QUERY);
        let own = TestTool::new().exported_query("ask", &untitled, QUERY);
        assert_eq!(problem(own).file, "queries/ask/definition.json");
        let broken = asks.clone().file("queries/ask/definition.json", "{");
        assert_eq!(problem(broken).file, "queries/ask/definition.json");
        let external = asks.external_query("queries/ask", "meals", &untitled);
        assert_eq!(
            problem(external).file,
            "queries/ask/external-queries/meals.json"
        );
    }

    #[test]
    fn where_it_is_and_what_it_says_it_does_agree() {
        let writes = definition("add", json!({}));
        let of_a_query = TestTool::new().exported_query("ask", &writes, QUERY);
        assert_eq!(problem(of_a_query).kind, ProblemKind::QueryThatWrites);
        let of_a_mutation = TestTool::new().exported_mutation("add", &reads(), MUTATION);
        assert_eq!(
            problem(of_a_mutation).kind,
            ProblemKind::MutationThatOnlyReads
        );
        let mutates =
            TestTool::new()
                .query("ask", QUERY)
                .external_mutation("queries/ask", "add", &writes);
        assert_eq!(problem(mutates).kind, ProblemKind::QueryThatMutates);
    }

    #[test]
    fn a_tool_has_each_definition_once() {
        let twice = TestTool::new()
            .exported_query("ask", &reads(), QUERY)
            .exported_query("ask-again", &reads(), QUERY);
        assert_eq!(
            problem(twice).kind,
            ProblemKind::DefinitionRepeated("queries/ask".to_string())
        );
    }
}

#[test]
fn of_a_broken_tool_what_still_works_is_there_to_repair_it() {
    let works = word_list().bundle().made_by_fictional_author("Marta");
    let whole = works.clone().compile().unwrap();
    let mut files = works.files().clone();
    let manifest = r#"{ "name": "Paraules", "icon": "icon.svg", "saidByAnOlderApp": true }"#;
    files.insert("manifest.json".to_string(), manifest.into());
    files.insert("notifications/words/no-such-op.js".to_string(), "".into());
    let broken = ToolBundle::new(files).unwrap();

    let ToolToRepair { tool, problems } = broken.clone().compile_for_repair().unwrap();

    assert!(broken.clone().compile().is_err());
    let broken_files: Vec<&str> = problems.iter().map(|it| it.file.as_str()).collect();
    assert!(broken_files.contains(&"manifest.json"), "{broken_files:?}");
    assert_eq!(tool.name(), "Paraules");
    assert_eq!(tool.id(), whole.id());
    assert_eq!(tool.rules_hash(), whole.rules_hash());
    assert_eq!(tool.bundle(), &broken);
    let repaired = works.as_version_after(&tool).compile().unwrap();
    assert_eq!(repaired.id(), whole.id());
}

#[test]
fn what_every_later_version_carries_is_beyond_repair() {
    let works = word_list().bundle().made_by_fictional_author("Marta");
    let rules = works
        .files()
        .keys()
        .find(|path| path.ends_with("validate.js"))
        .unwrap()
        .clone();
    let history = format!("history/{}/topics/words/topic.json", "0".repeat(64));
    for (path, contents) in [
        (rules.as_str(), "export function validate(op {"),
        ("genesis.json", "{}"),
        (history.as_str(), r#"{ "private": false }"#),
    ] {
        let mut files = works.files().clone();
        files.insert(path.to_string(), contents.into());
        let broken = ToolBundle::new(files).unwrap();
        assert!(broken.compile_for_repair().is_err(), "{path}");
    }
}

#[test]
fn a_manifest_that_cant_be_read_hides_nothing_else_that_is_wrong() {
    let works = word_list().bundle().made_by_fictional_author("Marta");
    let with = |path: &str| {
        let mut files = works.files().clone();
        let manifest = r#"{ "name": "Paraules", "icon": "icon.svg", "saidByAnOlderApp": true }"#;
        files.insert("manifest.json".to_string(), manifest.into());
        files.insert(path.to_string(), "".into());
        ToolBundle::new(files).unwrap().compile_for_repair()
    };
    let problems = with("notes.txt").unwrap().problems;
    let files: Vec<&str> = problems.iter().map(|it| it.file.as_str()).collect();
    assert_eq!(files, ["manifest.json", "notes.txt"]);
    assert!(with("rules/notes.txt").is_err());
}

#[test]
fn a_tool_that_doesnt_even_say_its_name_can_be_repaired_too() {
    let works = word_list().bundle().made_by_fictional_author("Marta");
    let mut files = works.files().clone();
    files.insert("manifest.json".to_string(), "[]".into());
    let broken = ToolBundle::new(files).unwrap();
    assert_eq!(broken.name_and_icon(), None);
    assert_eq!(broken.compile_for_repair().unwrap().tool.name(), "");
}
