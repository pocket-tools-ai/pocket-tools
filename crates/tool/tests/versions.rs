//! A tool's identity (its author and the bundle it began as), and the
//! earlier rules its bundle carries: what was written under them is still
//! judged by them.

use std::collections::BTreeMap;

use serde_json::json;
use tool::{NoContext, Op, ProblemKind, Tool, ToolBundle, ToolError, ToolIdentity};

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
        .unwrap()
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
fn a_tool_is_named_after_its_author_and_the_bundle_it_began_as() {
    let first = authored(list_files(ANY_TEXT));
    let identity = ToolIdentity {
        author: author(),
        original_bundle_hash: first.bundle().hash().unwrap(),
    };
    assert_eq!(first.identity(), Some(identity.clone()));
    assert_eq!(first.network_id(), identity.network_id());

    // Its later versions say which bundle that was, and stay in its network
    // whatever their files.
    let stricter = ToolBundle::new(list_files(SHORT_TEXT))
        .unwrap()
        .as_version_after(&first)
        .unwrap()
        .compile()
        .unwrap();
    assert_eq!(stricter.identity(), Some(identity.clone()));
    assert_eq!(stricter.manifest.nonce, None);
    assert_eq!(
        stricter.manifest.original_bundle_hash,
        Some(identity.original_bundle_hash.clone())
    );
    assert_eq!(first.network_id(), stricter.network_id());
    assert_eq!(first.versions_topic_id(), stricter.versions_topic_id());
    assert_ne!(first.rules_hash(), stricter.rules_hash());

    // Another tool can't begin in its network: not one with other files
    // under the same nonce, not the same files under another nonce, and not
    // the same bundle with someone else's name on it.
    let other_files = made_by(&author(), &nonce(), list_files(SHORT_TEXT));
    let other_nonce = made_by(&author(), &"00".repeat(16), list_files(ANY_TEXT));
    let someone_elses = made_by(&"ef".repeat(32), &nonce(), list_files(ANY_TEXT));
    for other in [&other_files, &other_nonce, &someone_elses] {
        assert_ne!(other.network_id(), first.network_id());
    }
    let claimed_by_someone_else = ToolIdentity {
        author: "ef".repeat(32),
        ..identity
    };
    assert_ne!(claimed_by_someone_else.network_id(), first.network_id());

    // Nobody's tool yet: no identity.
    assert_eq!(compile(list_files(ANY_TEXT)).identity(), None);
}

#[test]
fn an_identity_is_whole_or_nothing() {
    let author = "ab".repeat(32);
    let hash = "12".repeat(32);
    let nonce = "cd".repeat(16);
    for identity in [
        // Too short.
        r#""author": "abab", "nonce": "cd""#.to_string(),
        // An author alone.
        format!(r#""author": "{author}""#),
        // Not lowercase.
        format!(r#""author": "{}", "nonce": "{nonce}""#, "AB".repeat(32)),
        // Nobody's bundle with a past.
        format!(r#""originalBundleHash": "{hash}""#),
        // The beginning of a tool and a later version of one, at once.
        format!(r#""author": "{author}", "nonce": "{nonce}", "originalBundleHash": "{hash}""#),
        // Not a hash.
        format!(r#""author": "{author}", "originalBundleHash": "{nonce}""#),
    ] {
        let manifest = format!(r#"{{ "name": "Llista", "icon": "icon.svg", {identity} }}"#);
        let mut files = list_files(ANY_TEXT);
        files.insert("manifest.json".to_string(), manifest.clone().into_bytes());
        let refused = ToolBundle::new(files).unwrap().compile();
        assert!(
            matches!(&refused, Err(ToolError(problems)) if problems[0].kind == ProblemKind::InvalidIdentity),
            "{manifest}"
        );
    }
}

#[test]
fn the_next_version_keeps_the_identity_and_the_rules_before_it() {
    let first = authored(list_files(ANY_TEXT));
    let first_rules = first.rules_hash().to_hex().to_string();

    // A new look: same rules, nothing to keep.
    let mut restyled = list_files(ANY_TEXT);
    restyled.insert("index.html".to_string(), b"<h1>Llista</h1>".to_vec());
    let second = ToolBundle::new(restyled)
        .unwrap()
        .as_version_after(&first)
        .unwrap()
        .compile()
        .unwrap();
    assert_eq!(second.identity(), first.identity());
    assert_eq!(second.rules_hash(), first.rules_hash());
    assert_eq!(second.earlier_rules().count(), 0);

    // New rules: the ones before are kept, under their hash.
    let third = ToolBundle::new(list_files(SHORT_TEXT))
        .unwrap()
        .as_version_after(&second)
        .unwrap()
        .compile()
        .unwrap();
    assert_eq!(third.identity(), first.identity());
    assert_eq!(
        third.earlier_rules().collect::<Vec<_>>(),
        vec![first_rules.as_str()]
    );
    assert!(third.carries_rules_of(&first));
    assert!(!first.carries_rules_of(&third));
    assert!(third.files().contains_key(&format!(
        "history/{first_rules}/topics/items/ops/add-item/validate.js"
    )));

    // Each operation is judged by the rules it was written under.
    let third_rules = third.rules_hash().to_hex().to_string();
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
        .unwrap()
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
        "manifest.json".to_string(),
        format!(
            r#"{{ "name": "Llista", "icon": "icon.svg", "author": "{}", "nonce": "{}" }}"#,
            "ef".repeat(32),
            "00".repeat(16)
        )
        .into_bytes(),
    );
    let next = ToolBundle::new(edited)
        .unwrap()
        .as_version_after(&first)
        .unwrap()
        .compile()
        .unwrap();
    assert_eq!(next.identity(), first.identity());
    let first_rules = first.rules_hash().to_hex().to_string();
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
        .as_version_after(&first)
        .unwrap();
    let mut files = next.files().clone();
    let first_rules = first.rules_hash().to_hex().to_string();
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
        .unwrap()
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
        .unwrap()
        .compile()
        .unwrap();
    assert_eq!(next.is_private("items"), Some(false));
    assert_eq!(
        next.topic_id("items", "").unwrap(),
        first.topic_id("items", "").unwrap()
    );
    assert!(next.topic_id("nothing", "").is_err());
}
