use std::collections::BTreeMap;

use tool::{BundleError, GroupOp, Problem, ProblemKind, Tool, ToolBundle, ToolError};

const MAX_UNPACKED_BYTES: u64 = 1024 * 1024;

fn read(files: BTreeMap<String, Vec<u8>>) -> Result<Tool, ToolError> {
    ToolBundle::new(files)
        .unwrap()
        .made_by_stand_in("the author")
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

fn word_list_files() -> BTreeMap<String, Vec<u8>> {
    let files = [
        (
            "view/ui/manifest.json",
            r#"{ "name": "Paraules", "icon": "icon.svg" }"#,
        ),
        (
            "view/ui/icon.svg",
            "<svg xmlns='http://www.w3.org/2000/svg'/>",
        ),
        (
            "view/ui/index.html",
            "<!doctype html><title>Paraules</title>",
        ),
        ("rules/topics/words/topic.json", r#"{ "private": false }"#),
        (
            "rules/topics/words/ops/add-word/schema.json",
            r#"{ "type": "object", "required": ["word"] }"#,
        ),
        (
            "rules/topics/words/ops/add-word/validate.js",
            "export function validate(op) { return op.payload.word.length > 0; }",
        ),
        (
            "view/notifications/words/add-word.js",
            "export function notify(op) { return { title: 'Paraules', body: op.payload.word }; }",
        ),
    ];
    files
        .into_iter()
        .map(|(path, contents)| (path.to_string(), contents.as_bytes().to_vec()))
        .collect()
}

fn with_file(
    mut files: BTreeMap<String, Vec<u8>>,
    path: &str,
    contents: &str,
) -> BTreeMap<String, Vec<u8>> {
    files.insert(path.to_string(), contents.as_bytes().to_vec());
    files
}

fn without_file(mut files: BTreeMap<String, Vec<u8>>, path: &str) -> BTreeMap<String, Vec<u8>> {
    files.remove(path);
    files
}

#[test]
fn reads_manifest_topic_types_and_op_types() {
    let tool = read(word_list_files()).unwrap();
    assert_eq!(tool.manifest.name, "Paraules");

    let words = &tool.topic_types["words"];
    assert!(!words.private);
    let add_word = &words.op_types["add-word"];
    assert!(add_word.notify.is_some());
    assert!(tool.icon().starts_with(b"<svg"));
}

#[test]
fn reads_short_lived_message_types() {
    let tool = read(with_file(
        word_list_files(),
        "rules/topics/words/ephemeral/typing/schema.json",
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

    let with_script = read(with_file(
        word_list_files(),
        "rules/topics/words/ephemeral/typing/validate.js",
        "export function validate() { return true; }",
    ));
    assert!(kinds(with_script).contains(&ProblemKind::UnexpectedFile));
}

#[test]
fn a_page_needs_no_topic_types() {
    let files = [
        (
            "view/ui/manifest.json",
            r#"{ "name": "Web", "icon": "icon.svg" }"#,
        ),
        ("view/ui/icon.svg", "<svg/>"),
        ("view/ui/index.html", "<h1>Hola</h1>"),
    ];
    let files = files
        .into_iter()
        .map(|(path, contents)| (path.to_string(), contents.as_bytes().to_vec()))
        .collect();
    assert!(read(files).unwrap().topic_types.is_empty());
}

#[test]
fn changing_the_look_keeps_the_network() {
    let original = read(word_list_files()).unwrap();
    let restyled = read(with_file(
        word_list_files(),
        "view/ui/style.css",
        "h1 { color: red }",
    ))
    .unwrap();
    let renamed = read(with_file(
        word_list_files(),
        "view/ui/manifest.json",
        r#"{ "name": "Mots", "icon": "icon.svg" }"#,
    ))
    .unwrap();
    assert_eq!(original.network_id(), restyled.network_id());
    assert_eq!(original.network_id(), renamed.network_id());
}

#[test]
fn changing_the_rules_changes_the_network() {
    let original = read(word_list_files()).unwrap();
    let stricter = read(with_file(
        word_list_files(),
        "rules/topics/words/ops/add-word/validate.js",
        "export function validate(op) { return op.payload.word.length > 2; }",
    ))
    .unwrap();
    let made_private = read(with_file(
        word_list_files(),
        "rules/topics/words/topic.json",
        r#"{ "private": true }"#,
    ))
    .unwrap();
    let with_notify_removed = read(without_file(
        word_list_files(),
        "view/notifications/words/add-word.js",
    ))
    .unwrap();
    assert_ne!(original.network_id(), stricter.network_id());
    assert_ne!(original.network_id(), made_private.network_id());
    // A notification is not a rule.
    assert_eq!(original.network_id(), with_notify_removed.network_id());
}

#[test]
fn a_zip_round_trips_and_is_reproducible() {
    let bundle = ToolBundle::new(word_list_files())
        .unwrap()
        .made_by_stand_in("the author");
    let zip = bundle.to_zip().unwrap();
    assert_eq!(zip, bundle.to_zip().unwrap());
    let reopened = ToolBundle::from_zip(&zip, MAX_UNPACKED_BYTES).unwrap();
    assert_eq!(reopened, bundle);
    assert_eq!(
        reopened.compile().unwrap().network_id(),
        bundle.clone().compile().unwrap().network_id()
    );
}

#[test]
fn a_tool_gives_back_its_bundle() {
    let bundle = ToolBundle::new(word_list_files())
        .unwrap()
        .made_by_stand_in("the author");
    assert_eq!(bundle.clone().compile().unwrap().bundle(), &bundle);
}

#[test]
fn an_oversized_zip_is_refused() {
    let big = with_file(word_list_files(), "big.txt", &"a".repeat(4096));
    let zip = ToolBundle::new(big).unwrap().to_zip().unwrap();
    assert!(matches!(
        ToolBundle::from_zip(&zip, 2048),
        Err(BundleError::TooLarge(2048))
    ));
}

#[test]
fn every_problem_is_named_at_once_with_where_it_is() {
    let files = without_file(word_list_files(), "view/ui/icon.svg");
    let files = without_file(files, "rules/topics/words/ops/add-word/validate.js");
    let files = with_file(files, "rules/topics/words/stray.txt", "hola");
    let mut found: Vec<(String, ProblemKind)> = problems(read(files))
        .into_iter()
        .map(|problem| (problem.file, problem.kind))
        .collect();
    found.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(
        found,
        [
            (
                "rules/topics/words/ops/add-word".to_string(),
                ProblemKind::IncompleteOpType
            ),
            (
                "rules/topics/words/stray.txt".to_string(),
                ProblemKind::UnexpectedFile
            ),
            (
                "view/ui/manifest.json".to_string(),
                ProblemKind::MissingIcon("icon.svg".to_string())
            ),
        ]
    );
}

#[test]
fn an_op_type_needs_schema_and_validate() {
    let files = without_file(
        word_list_files(),
        "rules/topics/words/ops/add-word/validate.js",
    );
    assert!(kinds(read(files)).contains(&ProblemKind::IncompleteOpType));
}

#[test]
fn a_topic_type_needs_its_config() {
    let files = without_file(word_list_files(), "rules/topics/words/topic.json");
    assert!(problems(read(files)).contains(&Problem {
        file: "rules/topics/words/topic.json".to_string(),
        kind: ProblemKind::MissingFile,
    }));
}

#[test]
fn group_ops_can_be_notified_but_not_redefined() {
    let private = with_file(
        word_list_files(),
        "rules/topics/words/topic.json",
        r#"{ "private": true }"#,
    );
    let notified = with_file(
        private.clone(),
        "view/notifications/words/add-member.js",
        "export function notify() { return { title: 'Paraules', body: 'Nova persona' }; }",
    );
    let tool = read(notified).unwrap();
    assert!(
        tool.topic_types["words"]
            .group_notify
            .contains_key(&GroupOp::AddMember)
    );

    let redefined = with_file(
        private,
        "rules/topics/words/ops/add-member/schema.json",
        "{}",
    );
    assert!(kinds(read(redefined)).contains(&ProblemKind::GroupOpRedefined));
}

#[test]
fn group_ops_do_not_belong_in_public_topics() {
    let files = with_file(
        word_list_files(),
        "view/notifications/words/add-member.js",
        "export function notify() { return null; }",
    );
    assert!(kinds(read(files)).contains(&ProblemKind::GroupOpInPublicTopic));
}

#[test]
fn stray_files_under_topics_are_refused() {
    let files = with_file(word_list_files(), "rules/topics/words/notes.txt", "hola");
    assert!(kinds(read(files)).contains(&ProblemKind::UnexpectedFile));
}

#[test]
fn paths_cannot_leave_the_tool() {
    let files = with_file(word_list_files(), "../outside.txt", "hola");
    assert!(matches!(
        ToolBundle::new(files),
        Err(BundleError::OutsideTheTool(_))
    ));
}

#[test]
fn the_icon_must_be_among_the_files() {
    let files = without_file(word_list_files(), "view/ui/icon.svg");
    assert!(kinds(read(files)).contains(&ProblemKind::MissingIcon("icon.svg".to_string())));
}

#[test]
fn rules_that_cannot_run_are_each_named() {
    let files = with_file(
        with_file(
            word_list_files(),
            "rules/topics/words/ops/add-word/schema.json",
            r#"{ "type": "no-such-type" }"#,
        ),
        "rules/topics/words/ops/add-word/validate.js",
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
    let files = with_file(
        word_list_files(),
        "view/notifications/words/remove-word.js",
        "export function notify() { return null; }",
    );
    assert_eq!(
        problems(read(files)),
        [Problem {
            file: "view/notifications/words/remove-word.js".to_string(),
            kind: ProblemKind::NotifiesNothing,
        }]
    );
}
