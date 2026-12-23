//! A tool's genesis (who made it, a nonce and the rules it began with), and the
//! earlier rules its bundle carries: what was written under them is still
//! judged by them.

use std::collections::BTreeMap;

use serde_json::json;
use tool::{
    Author, Genesis, GenesisNonce, HISTORY_DIR, NetworkId, NoContext, ProblemKind, RulesHash, Tool,
    ToolBundle, ToolError, WrittenOp,
};

fn list_files(validate: &str) -> BTreeMap<String, Vec<u8>> {
    [
        (
            "view/ui/manifest.json",
            r#"{ "name": "Llista", "icon": "icon.svg" }"#,
        ),
        ("view/ui/icon.svg", "<svg/>"),
        ("view/ui/index.html", "<h1>Hola</h1>"),
        ("rules/topics/items/topic.json", r#"{ "private": false }"#),
        (
            "rules/topics/items/ops/add-item/schema.json",
            r#"{ "type": "object", "required": ["text"] }"#,
        ),
        ("rules/topics/items/ops/add-item/validate.js", validate),
    ]
    .into_iter()
    .map(|(path, contents)| (path.to_string(), contents.as_bytes().to_vec()))
    .collect()
}

const ANY_TEXT: &str = "export function validate(op) { return op.payload.text.length > 0; }";
const SHORT_TEXT: &str = "export function validate(op) { return op.payload.text.length > 0 && op.payload.text.length < 5; }";

fn author() -> Author {
    Author::from([0xab; 32])
}

fn nonce() -> GenesisNonce {
    GenesisNonce::from([0xcd; 16])
}

/// The bundle a tool begins as.
fn authored(files: BTreeMap<String, Vec<u8>>) -> Tool {
    made_by(author(), nonce(), files)
}

fn made_by(author: Author, nonce: GenesisNonce, files: BTreeMap<String, Vec<u8>>) -> Tool {
    ToolBundle::new(files)
        .unwrap()
        .made_by(author, nonce)
        .compile()
        .unwrap()
}

fn add_item(text: &str, rules: RulesHash) -> WrittenOp {
    WrittenOp {
        author: Author::stand_in("anna"),
        op_type: "add-item".to_string(),
        payload: json!({ "text": text }),
        blobs: Vec::new(),
        rules,
    }
}

#[test]
fn a_tool_is_named_after_its_genesis() {
    let first = authored(list_files(ANY_TEXT));
    let genesis = Genesis {
        author: author(),
        nonce: nonce(),
        rules: first.rules_hash(),
    };
    assert_eq!(first.genesis(), &genesis);
    // The manifest is left as it was: it is free to change.
    assert_eq!(
        first.files()["view/ui/manifest.json"],
        list_files(ANY_TEXT)["view/ui/manifest.json"]
    );
    assert_eq!(first.network_id(), genesis.network_id());
    // However its file is spelled.
    let mut respelled = first.files().clone();
    respelled.insert(
        "genesis.json".to_string(),
        serde_json::to_vec(&genesis).unwrap(),
    );
    assert_ne!(respelled["genesis.json"], first.files()["genesis.json"]);
    let respelled = ToolBundle::new(respelled).unwrap().compile().unwrap();
    assert_eq!(respelled.network_id(), first.network_id());
    assert_ne!(
        first.network_id(),
        NetworkId::of(&first.files()["genesis.json"])
    );

    // Every later version carries the genesis as it was written, so it is in
    // the tool's network whatever else its files say.
    let mut renamed = list_files(SHORT_TEXT);
    renamed.insert(
        "view/ui/manifest.json".to_string(),
        br#"{ "name": "Compra", "icon": "icon.svg" }"#.to_vec(),
    );
    let stricter = ToolBundle::new(renamed)
        .unwrap()
        .as_version_after(&first)
        .compile()
        .unwrap();
    assert_eq!(
        stricter.files()["genesis.json"],
        first.files()["genesis.json"]
    );
    assert_eq!(stricter.genesis(), &genesis);
    assert_eq!(stricter.manifest.name, "Compra");
    assert_eq!(first.network_id(), stricter.network_id());
    assert_eq!(first.versions_topic_id(), stricter.versions_topic_id());
    assert_ne!(first.rules_hash(), stricter.rules_hash());

    // Another author, another nonce or other rules to begin with make
    // another tool, in a network of its own.
    let someone_elses = made_by(Author::from([0xef; 32]), nonce(), list_files(ANY_TEXT));
    let other_nonce = made_by(author(), GenesisNonce::from([0; 16]), list_files(ANY_TEXT));
    let other_rules = made_by(author(), nonce(), list_files(SHORT_TEXT));
    for other in [&someone_elses, &other_nonce, &other_rules] {
        assert_ne!(other.network_id(), first.network_id());
    }
    // The same genesis with another look is the same tool.
    let mut restyled = list_files(ANY_TEXT);
    restyled.insert(
        "view/ui/index.html".to_string(),
        b"<h1>Llista</h1>".to_vec(),
    );
    assert_eq!(
        made_by(author(), nonce(), restyled).network_id(),
        first.network_id()
    );
}

#[test]
fn files_without_a_genesis_are_not_a_tool() {
    let nobodys = ToolBundle::new(list_files(ANY_TEXT)).unwrap().compile();
    let Err(ToolError(problems)) = nobodys else {
        panic!("files nobody made a tool of compiled");
    };
    assert_eq!(problems.len(), 1);
    assert_eq!(problems[0].file, "genesis.json");
    assert_eq!(problems[0].kind, ProblemKind::NobodysFiles);
    assert_eq!(
        problems[0].to_string(),
        "genesis.json: is missing: files are a tool once its genesis says who made it"
    );
}

#[test]
fn a_genesis_is_whole_and_holds_for_the_bundle() {
    let first = authored(list_files(ANY_TEXT));
    let rules = first.rules_hash().to_string();
    let (author, nonce) = (author(), nonce());
    let refused = |genesis: String, files: BTreeMap<String, Vec<u8>>| {
        let mut files = files;
        files.insert("genesis.json".to_string(), genesis.clone().into_bytes());
        match ToolBundle::new(files).unwrap().compile() {
            Err(ToolError(problems)) => problems[0].kind.clone(),
            Ok(_) => panic!("{genesis} should not make a tool"),
        }
    };
    for genesis in [
        // Too short, not lowercase, a part missing, a part too many.
        format!(r#"{{ "author": "abab", "nonce": "{nonce}", "rules": "{rules}" }}"#),
        format!(
            r#"{{ "author": "{}", "nonce": "{nonce}", "rules": "{rules}" }}"#,
            "AB".repeat(32)
        ),
        format!(r#"{{ "author": "{author}", "nonce": "{nonce}", "rules": "{nonce}" }}"#),
    ] {
        assert_eq!(
            refused(genesis, list_files(ANY_TEXT)),
            ProblemKind::InvalidGenesis
        );
    }
    for genesis in [
        format!(r#"{{ "author": "{author}", "nonce": "{nonce}" }}"#),
        format!(
            r#"{{ "author": "{author}", "nonce": "{nonce}", "rules": "{rules}", "name": "x" }}"#
        ),
    ] {
        assert!(matches!(
            refused(genesis, list_files(ANY_TEXT)),
            ProblemKind::InvalidJson(_)
        ));
    }
    // The rules it says the tool began with are still in the bundle:
    // today's, or among the earlier ones it carries.
    let sound = format!(r#"{{ "author": "{author}", "nonce": "{nonce}", "rules": "{rules}" }}"#);
    assert_eq!(
        refused(sound, list_files(SHORT_TEXT)),
        ProblemKind::GenesisRulesMissing
    );
}

#[test]
fn a_clone_is_a_tool_of_its_own() {
    let first = authored(list_files(ANY_TEXT));
    let stricter = ToolBundle::new(list_files(SHORT_TEXT))
        .unwrap()
        .as_version_after(&first)
        .compile()
        .unwrap();
    assert!(stricter.rules(&first.rules_hash()).is_some());

    let cloner = Author::from([0xef; 32]);
    let clone = stricter
        .bundle()
        .clone()
        .made_by(cloner, GenesisNonce::from([0; 16]))
        .compile()
        .unwrap();
    let genesis = clone.genesis();
    assert_eq!(genesis.author, cloner);
    // It begins with the rules it was cloned with, and none of the past.
    assert_eq!(genesis.rules, stricter.rules_hash());
    assert!(
        !clone
            .files()
            .keys()
            .any(|path| path.starts_with(HISTORY_DIR))
    );
    assert_ne!(clone.network_id(), stricter.network_id());
}

#[test]
fn the_next_version_keeps_the_genesis_and_the_rules_before_it() {
    let first = authored(list_files(ANY_TEXT));
    let first_rules = first.rules_hash();

    // A new look: same rules, nothing to keep.
    let mut restyled = list_files(ANY_TEXT);
    restyled.insert(
        "view/ui/index.html".to_string(),
        b"<h1>Llista</h1>".to_vec(),
    );
    let second = ToolBundle::new(restyled)
        .unwrap()
        .as_version_after(&first)
        .compile()
        .unwrap();
    assert_eq!(second.genesis(), first.genesis());
    assert_eq!(second.rules_hash(), first.rules_hash());
    assert!(
        !second
            .files()
            .keys()
            .any(|path| path.starts_with(HISTORY_DIR))
    );

    // New rules: the ones before are kept, under their hash.
    let third = ToolBundle::new(list_files(SHORT_TEXT))
        .unwrap()
        .as_version_after(&second)
        .compile()
        .unwrap();
    assert_eq!(third.genesis(), first.genesis());
    assert!(third.rules(&first.rules_hash()).is_some());
    assert!(first.rules(&third.rules_hash()).is_none());
    assert!(third.files().contains_key(&format!(
        "history/{first_rules}/topics/items/ops/add-item/validate.js"
    )));

    // Each operation is judged by the rules it was written under.
    let long = "massa llarg";
    assert!(
        third
            .validate("items", &add_item(long, first_rules), &NoContext)
            .is_ok_and(|verdict| verdict.is_ok())
    );
    assert!(
        third
            .validate("items", &add_item(long, third.rules_hash()), &NoContext)
            .is_ok_and(|verdict| verdict.is_err())
    );
    let never_the_tools = RulesHash::of(b"rules the tool never had");
    assert!(
        third
            .validate("items", &add_item(long, never_the_tools), &NoContext)
            .is_ok_and(|verdict| verdict.is_err())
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
        "genesis.json".to_string(),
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
    assert_eq!(next.genesis(), first.genesis());
    assert!(next.rules(&first.rules_hash()).is_some());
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
        "rules/topics/items/topic.json".to_string(),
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
    // A type the new rules drop names no topics any more, as if it never
    // was; what was written in them is still judged by the rules it was
    // written under.
    let mut renamed = list_files(ANY_TEXT);
    for path in list_files(ANY_TEXT)
        .keys()
        .filter(|path| path.starts_with("rules/topics/items/"))
    {
        let contents = renamed.remove(path).unwrap();
        renamed.insert(
            path.replace("rules/topics/items/", "rules/topics/things/"),
            contents,
        );
    }
    let next = ToolBundle::new(renamed)
        .unwrap()
        .as_version_after(&first)
        .compile()
        .unwrap();
    assert_eq!(next.is_private("items"), None);
    assert!(next.topic_id("items", "").is_err());
    assert!(next.topic_id("nothing", "").is_err());
    assert_eq!(next.is_private("things"), Some(false));
    assert!(
        next.rules(&first.rules_hash())
            .unwrap()
            .contains_key("items")
    );
}

#[test]
fn a_tool_that_began_with_no_topics_can_get_one() {
    let without_topics: BTreeMap<String, Vec<u8>> = list_files(ANY_TEXT)
        .into_iter()
        .filter(|(path, _)| !path.starts_with("rules/topics/"))
        .collect();
    let page = authored(without_topics.clone());
    assert!(page.topic_types.is_empty());

    // Its look can still change.
    let mut restyled = without_topics;
    restyled.insert(
        "view/ui/index.html".to_string(),
        b"<h1>Llista</h1>".to_vec(),
    );
    let restyled = ToolBundle::new(restyled)
        .unwrap()
        .as_version_after(&page)
        .compile()
        .unwrap();
    assert_eq!(restyled.genesis(), page.genesis());

    let with_a_topic = ToolBundle::new(list_files(ANY_TEXT))
        .unwrap()
        .as_version_after(&page);
    assert!(
        with_a_topic
            .files()
            .keys()
            .all(|path| !path.starts_with("history/"))
    );
    let with_a_topic = with_a_topic.compile().unwrap();
    assert_eq!(with_a_topic.genesis(), page.genesis());
    assert_eq!(with_a_topic.network_id(), page.network_id());
    assert!(with_a_topic.topic_id("items", "").is_ok());
    assert!(
        with_a_topic
            .rules(&page.rules_hash())
            .is_some_and(|began_with| began_with.is_empty())
    );

    // Nothing is written under no topics, so it may go back to none, and
    // on to other topics after that.
    let none_again = ToolBundle::new(restyled.files().clone())
        .unwrap()
        .as_version_after(&with_a_topic)
        .compile()
        .unwrap();
    assert!(none_again.topic_types.is_empty());
    let other_topics = ToolBundle::new(list_files(SHORT_TEXT))
        .unwrap()
        .as_version_after(&none_again)
        .compile()
        .unwrap();
    for earlier in [page.rules_hash(), with_a_topic.rules_hash()] {
        assert!(other_topics.rules(&earlier).is_some());
    }
    // The topics it had still can't come back.
    let Err(ToolError(problems)) = ToolBundle::new(list_files(ANY_TEXT))
        .unwrap()
        .as_version_after(&other_topics)
        .compile()
    else {
        panic!("rules came back");
    };
    assert_eq!(problems[0].kind, ProblemKind::RulesCameBack);
}

#[test]
fn every_tool_carries_the_rules_of_no_topics() {
    let list = authored(list_files(ANY_TEXT));
    assert!(
        list.rules(&RulesHash::of_no_files())
            .is_some_and(|none| none.is_empty())
    );
    let mut nothing = list_files(ANY_TEXT);
    nothing.retain(|path, _| !path.starts_with("rules/topics/"));
    let topicless = ToolBundle::new(nothing)
        .unwrap()
        .as_version_after(&list)
        .compile()
        .unwrap();
    assert_eq!(topicless.rules_hash(), RulesHash::of_no_files());
    assert!(
        topicless
            .validate("items", &add_item("pa", topicless.rules_hash()), &NoContext)
            .is_ok_and(|verdict| verdict.is_err())
    );
}
