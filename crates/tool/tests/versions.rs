//! A tool's origin (who made it, a nonce and the rules it began with), and the
//! earlier rules its bundle carries: what was written under them is still
//! judged by them.

use std::collections::BTreeMap;

use serde_json::json;
use tool::{NoContext, Op, Origin, ProblemKind, Tool, ToolBundle, ToolError};

fn list_files(validate: &str) -> BTreeMap<String, Vec<u8>> {
    [
        (
            "manifest.json",
            r#"{ "name": "Llista", "icon": "icon.svg" }"#,
        ),
        ("icon.svg", "<svg/>"),
        ("index.html", "<h1>Hola</h1>"),
        ("topics/items/topic.json", r#"{ "private": false }"#),
        (
            "topics/items/ops/add-item/schema.json",
            r#"{ "type": "object", "required": ["text"] }"#,
        ),
        ("topics/items/ops/add-item/validate.js", validate),
    ]
    .into_iter()
    .map(|(path, contents)| (path.to_string(), contents.as_bytes().to_vec()))
    .collect()
}

const ANY_TEXT: &str = "export function validate(op) { return op.payload.text.length > 0; }";
const SHORT_TEXT: &str = "export function validate(op) { return op.payload.text.length > 0 && op.payload.text.length < 5; }";

fn compile(files: BTreeMap<String, Vec<u8>>) -> Tool {
    ToolBundle::new(files).unwrap().compile().unwrap()
}

fn author() -> String {
    "ab".repeat(32)
}

fn nonce() -> String {
    "cd".repeat(16)
}

/// The bundle a tool begins as.
fn authored(files: BTreeMap<String, Vec<u8>>) -> Tool {
    made_by(&author(), &nonce(), files)
}

fn made_by(author: &str, nonce: &str, files: BTreeMap<String, Vec<u8>>) -> Tool {
    ToolBundle::new(files)
        .unwrap()
        .made_by(author, nonce)
        .compile()
        .unwrap()
}

fn add_item(text: &str, rules: &str) -> Op {
    Op {
        hash: "h".to_string(),
        author: "anna".to_string(),
        timestamp: 0,
        op_type: "add-item".to_string(),
        payload: json!({ "text": text }),
        deps: Vec::new(),
        rules: rules.to_string(),
    }
}

#[test]
fn a_tool_is_named_after_its_origin() {
    let first = authored(list_files(ANY_TEXT));
    let origin = Origin {
        author: author(),
        nonce: nonce(),
        rules: first.rules_hash().to_string(),
        cloned_from: None,
    };
    assert_eq!(first.origin(), Some(&origin));
    // The manifest is left as it was: it is free to change.
    assert_eq!(
        first.files()["manifest.json"],
        list_files(ANY_TEXT)["manifest.json"]
    );
    assert_eq!(
        first.network_id(),
        blake3::hash(&first.files()["origin.json"])
    );

    // Every later version carries the origin as it was written, so it is in
    // the tool's network whatever else its files say.
    let mut renamed = list_files(SHORT_TEXT);
    renamed.insert(
        "manifest.json".to_string(),
        br#"{ "name": "Compra", "icon": "icon.svg" }"#.to_vec(),
    );
    let stricter = ToolBundle::new(renamed)
        .unwrap()
        .as_version_after(&first)
        .compile()
        .unwrap();
    assert_eq!(
        stricter.files()["origin.json"],
        first.files()["origin.json"]
    );
    assert_eq!(stricter.origin(), Some(&origin));
    assert_eq!(stricter.manifest.name, "Compra");
    assert_eq!(first.network_id(), stricter.network_id());
    assert_eq!(first.versions_topic_id(), stricter.versions_topic_id());
    assert_ne!(first.rules_hash(), stricter.rules_hash());

    // Another author, another nonce or other rules to begin with make
    // another tool, in a network of its own.
    let someone_elses = made_by(&"ef".repeat(32), &nonce(), list_files(ANY_TEXT));
    let other_nonce = made_by(&author(), &"00".repeat(16), list_files(ANY_TEXT));
    let other_rules = made_by(&author(), &nonce(), list_files(SHORT_TEXT));
    for other in [&someone_elses, &other_nonce, &other_rules] {
        assert_ne!(other.network_id(), first.network_id());
    }
    // The same origin with another look is the same tool.
    let mut restyled = list_files(ANY_TEXT);
    restyled.insert("index.html".to_string(), b"<h1>Llista</h1>".to_vec());
    assert_eq!(
        made_by(&author(), &nonce(), restyled).network_id(),
        first.network_id()
    );

    // Nobody's tool yet: no origin.
    assert_eq!(compile(list_files(ANY_TEXT)).origin(), None);
}

#[test]
fn an_origin_is_whole_and_holds_for_the_bundle() {
    let first = authored(list_files(ANY_TEXT));
    let rules = first.rules_hash().to_string();
    let (author, nonce) = (author(), nonce());
    let refused = |origin: String, files: BTreeMap<String, Vec<u8>>| {
        let mut files = files;
        files.insert("origin.json".to_string(), origin.clone().into_bytes());
        match ToolBundle::new(files).unwrap().compile() {
            Err(ToolError(problems)) => problems[0].kind.clone(),
            Ok(_) => panic!("{origin} should not make a tool"),
        }
    };
    for origin in [
        // Too short, not lowercase, a part missing, a part too many.
        format!(r#"{{ "author": "abab", "nonce": "{nonce}", "rules": "{rules}" }}"#),
        format!(
            r#"{{ "author": "{}", "nonce": "{nonce}", "rules": "{rules}" }}"#,
            "AB".repeat(32)
        ),
        format!(r#"{{ "author": "{author}", "nonce": "{nonce}", "rules": "{nonce}" }}"#),
    ] {
        assert_eq!(
            refused(origin, list_files(ANY_TEXT)),
            ProblemKind::InvalidOrigin
        );
    }
    for origin in [
        format!(r#"{{ "author": "{author}", "nonce": "{nonce}" }}"#),
        format!(
            r#"{{ "author": "{author}", "nonce": "{nonce}", "rules": "{rules}", "name": "x" }}"#
        ),
    ] {
        assert!(matches!(
            refused(origin, list_files(ANY_TEXT)),
            ProblemKind::InvalidJson(_)
        ));
    }
    // The rules it says the tool began with are still in the bundle:
    // today's, or among the earlier ones it carries.
    let sound = format!(r#"{{ "author": "{author}", "nonce": "{nonce}", "rules": "{rules}" }}"#);
    assert_eq!(
        refused(sound, list_files(SHORT_TEXT)),
        ProblemKind::OriginalRulesMissing
    );
}

#[test]
fn a_clone_is_a_tool_of_its_own_that_points_back() {
    let first = authored(list_files(ANY_TEXT));
    let stricter = ToolBundle::new(list_files(SHORT_TEXT))
        .unwrap()
        .as_version_after(&first)
        .compile()
        .unwrap();
    assert_eq!(stricter.earlier_rules().count(), 1);

    let cloner = "ef".repeat(32);
    let clone = stricter
        .bundle()
        .cloned_by(&stricter, &cloner, &"00".repeat(16))
        .compile()
        .unwrap();
    let origin = clone.origin().unwrap();
    assert_eq!(origin.author, cloner);
    assert_eq!(
        origin.cloned_from,
        Some(stricter.network_id().to_hex().to_string())
    );
    // It begins with the rules it was cloned with, and none of the past.
    assert_eq!(origin.rules, stricter.rules_hash().to_string());
    assert_eq!(clone.earlier_rules().count(), 0);
    assert_ne!(clone.network_id(), stricter.network_id());

    // The pointer is a network's hash or nothing.
    let mut files = clone.files().clone();
    let pointing_nowhere = String::from_utf8(files["origin.json"].clone())
        .unwrap()
        .replace(&stricter.network_id().to_hex().to_string(), "somewhere");
    files.insert("origin.json".to_string(), pointing_nowhere.into_bytes());
    let refused = ToolBundle::new(files).unwrap().compile();
    assert!(
        matches!(&refused, Err(ToolError(problems)) if problems[0].kind == ProblemKind::InvalidOrigin),
        "{refused:?}"
    );
}

#[test]
fn the_next_version_keeps_the_origin_and_the_rules_before_it() {
    let first = authored(list_files(ANY_TEXT));
    let first_rules = first.rules_hash().to_string();

    // A new look: same rules, nothing to keep.
    let mut restyled = list_files(ANY_TEXT);
    restyled.insert("index.html".to_string(), b"<h1>Llista</h1>".to_vec());
    let second = ToolBundle::new(restyled)
        .unwrap()
        .as_version_after(&first)
        .compile()
        .unwrap();
    assert_eq!(second.origin(), first.origin());
    assert_eq!(second.rules_hash(), first.rules_hash());
    assert_eq!(second.earlier_rules().count(), 0);

    // New rules: the ones before are kept, under their hash.
    let third = ToolBundle::new(list_files(SHORT_TEXT))
        .unwrap()
        .as_version_after(&second)
        .compile()
        .unwrap();
    assert_eq!(third.origin(), first.origin());
    assert_eq!(
        third.earlier_rules().collect::<Vec<_>>(),
        vec![first_rules.as_str()]
    );
    assert!(third.rules(first.rules_hash()).is_some());
    assert!(first.rules(third.rules_hash()).is_none());
    assert!(third.files().contains_key(&format!(
        "history/{first_rules}/topics/items/ops/add-item/validate.js"
    )));

    // Each operation is judged by the rules it was written under.
    let third_rules = third.rules_hash().to_string();
    let long = "massa llarg";
    assert!(
        third
            .validate("items", &add_item(long, &first_rules), &NoContext)
            .is_ok()
    );
    assert!(
        third
            .validate("items", &add_item(long, &third_rules), &NoContext)
            .is_err()
    );
    assert!(
        third
            .validate("items", &add_item(long, &"00".repeat(32)), &NoContext)
            .is_err()
    );

    // Back to the first rules, as they were: each set of rules has one
    // place in the tool's past, so they can't be today's again.
    let came_back = ToolBundle::new(list_files(ANY_TEXT))
        .unwrap()
        .as_version_after(&third)
        .compile();
    assert!(
        matches!(&came_back, Err(ToolError(problems)) if problems[0].kind == ProblemKind::RulesCameBack),
        "{came_back:?}"
    );
}

#[test]
fn the_past_is_not_an_edits_to_write() {
    let first = authored(list_files(ANY_TEXT));
    let mut edited = list_files(SHORT_TEXT);
    // An edit that brings its own past, and someone else's name on it.
    edited.insert(
        format!("history/{}/topics/items/topic.json", "11".repeat(32)),
        br#"{ "private": true }"#.to_vec(),
    );
    edited.insert(
        "origin.json".to_string(),
        format!(
            r#"{{ "author": "{}", "nonce": "{}", "rules": "{}" }}"#,
            "ef".repeat(32),
            "00".repeat(16),
            "11".repeat(32)
        )
        .into_bytes(),
    );
    let next = ToolBundle::new(edited)
        .unwrap()
        .as_version_after(&first)
        .compile()
        .unwrap();
    assert_eq!(next.origin(), first.origin());
    let first_rules = first.rules_hash().to_string();
    assert_eq!(
        next.earlier_rules().collect::<Vec<_>>(),
        vec![first_rules.as_str()]
    );
}

#[test]
fn earlier_rules_must_hash_to_their_folders_name() {
    let first = authored(list_files(ANY_TEXT));
    let next = ToolBundle::new(list_files(SHORT_TEXT))
        .unwrap()
        .as_version_after(&first);
    let mut files = next.files().clone();
    let first_rules = first.rules_hash().to_string();
    files.insert(
        format!("history/{first_rules}/topics/items/ops/add-item/validate.js"),
        b"export function validate() { return true; }".to_vec(),
    );
    let refused = ToolBundle::new(files.clone()).unwrap().compile();
    assert!(
        matches!(&refused, Err(ToolError(problems)) if problems[0].kind == ProblemKind::HistoryMismatch),
        "{refused:?}"
    );
    // Nothing else lives under history/.
    let mut files = next.files().clone();
    files.insert("history/notes.txt".to_string(), b"hola".to_vec());
    let refused = ToolBundle::new(files).unwrap().compile();
    assert!(
        matches!(&refused, Err(ToolError(problems)) if problems[0].kind == ProblemKind::UnexpectedHistoryFile),
        "{refused:?}"
    );
}

#[test]
fn a_topic_type_stays_public_or_private() {
    let first = authored(list_files(ANY_TEXT));
    let mut made_private = list_files(SHORT_TEXT);
    made_private.insert(
        "topics/items/topic.json".to_string(),
        br#"{ "private": true }"#.to_vec(),
    );
    let refused = ToolBundle::new(made_private)
        .unwrap()
        .as_version_after(&first)
        .compile();
    assert!(
        matches!(&refused, Err(ToolError(problems)) if problems[0].kind == ProblemKind::PrivacyChanged("public")),
        "{refused:?}"
    );
    // A type the new rules drop still names its topics.
    let mut renamed = list_files(ANY_TEXT);
    for path in list_files(ANY_TEXT)
        .keys()
        .filter(|path| path.starts_with("topics/items/"))
    {
        let contents = renamed.remove(path).unwrap();
        renamed.insert(path.replace("topics/items/", "topics/things/"), contents);
    }
    let next = ToolBundle::new(renamed)
        .unwrap()
        .as_version_after(&first)
        .compile()
        .unwrap();
    assert_eq!(next.is_private("items"), Some(false));
    assert_eq!(
        next.topic_id("items", "").unwrap(),
        first.topic_id("items", "").unwrap()
    );
    assert!(next.topic_id("nothing", "").is_err());
}
