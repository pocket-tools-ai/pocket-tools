//! A tool's versions: only its author publishes them, they begin with the
//! bundle the tool is named after, every operation is
//! judged by the rules it names once a version has them, and nothing builds
//! on what was written after a later change of the rules.

use std::{collections::BTreeMap, sync::Arc};

use serde_json::json;
use tool::{Tool, ToolBundle};
use tool_node::{Database, NodeError, Op, Rejection, ToolStore, TopicId};

const AUTHOR: &str = "00000000000000000000000000000000000000000000000000000000000000aa";
const ANNA: &str = "00000000000000000000000000000000000000000000000000000000000000bb";

fn list_files(validate: &str, title: &str) -> BTreeMap<String, Vec<u8>> {
    [
        (
            "manifest.json",
            r#"{ "name": "Llista", "icon": "icon.svg" }"#,
        ),
        ("icon.svg", "<svg/>"),
        ("index.html", title),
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

/// The list as its author first made it: any text goes.
fn first() -> Arc<Tool> {
    Arc::new(
        ToolBundle::new(list_files(ANY_TEXT, "<h1>Hola</h1>"))
            .unwrap()
            .made_by(AUTHOR, &"00".repeat(16))
            .unwrap()
            .compile()
            .unwrap(),
    )
}

fn after(previous: &Tool, validate: &str, title: &str) -> Arc<Tool> {
    Arc::new(
        ToolBundle::new(list_files(validate, title))
            .unwrap()
            .as_version_after(previous)
            .unwrap()
            .compile()
            .unwrap(),
    )
}

/// The same rules with another look.
fn restyled() -> Arc<Tool> {
    after(&first(), ANY_TEXT, "<h1>Llista</h1>")
}

/// New rules: only short texts.
fn stricter() -> Arc<Tool> {
    after(&first(), SHORT_TEXT, "<h1>Hola</h1>")
}

/// The hash of a version's rules, which operations written under it name.
fn rules(tool: &Tool) -> String {
    tool.rules_hash().to_hex().to_string()
}

fn store(tool: Arc<Tool>) -> ToolStore {
    ToolStore::new(tool, Database::open_in_memory().unwrap()).unwrap()
}

/// The bundle version number `seq` pins when it publishes `tool`: the first
/// is always the bundle the tool began as.
fn pinned_bundle(tool: &Tool, seq: u64) -> String {
    if seq == 0 {
        tool.identity().unwrap().original_bundle_hash
    } else {
        tool.bundle().hash().unwrap()
    }
}

fn version(hash: &str, author: &str, seq: u64, tool: &Tool, deps: &[&str]) -> Op {
    Op {
        hash: hash.to_string(),
        author: author.to_string(),
        timestamp: seq,
        op_type: "version".to_string(),
        payload: json!({ "bundle": pinned_bundle(tool, seq), "rules": tool.rules_hash().to_hex().as_str() }),
        deps: deps.iter().map(|dep| dep.to_string()).collect(),
        rules: String::new(),
    }
}

/// Publishes `tool` as the author's version number `seq`, called `hash`.
fn release(store: &ToolStore, hash: &str, seq: u64, tool: &Tool, deps: &[&str]) {
    let versions = store.versions_topic().unwrap();
    store
        .receive(&versions.id, seq, &version(hash, AUTHOR, seq, tool, deps))
        .unwrap();
}

fn add_item(hash: &str, seq: u64, text: &str, under: &str, deps: &[&str]) -> Op {
    Op {
        hash: hash.to_string(),
        author: ANNA.to_string(),
        timestamp: seq,
        op_type: "add-item".to_string(),
        payload: json!({ "text": text }),
        deps: deps.iter().map(|dep| dep.to_string()).collect(),
        rules: under.to_string(),
    }
}

fn items(store: &ToolStore) -> TopicId {
    store.topic("items", "").unwrap().id
}

fn hashes(store: &ToolStore, topic: &TopicId) -> Vec<String> {
    let mut hashes: Vec<String> = store
        .logs(topic)
        .unwrap()
        .into_iter()
        .flat_map(|log| log.ops)
        .map(|op| op.hash)
        .collect();
    hashes.sort();
    hashes
}

#[test]
fn only_the_author_publishes_versions() {
    let store = store(first());
    let versions = store.versions_topic().unwrap().id;
    // Someone else's version, and things that are not versions.
    store
        .receive(&versions, 0, &version("x1", ANNA, 0, &first(), &[]))
        .unwrap();
    let mut not_a_version = version("o1", AUTHOR, 0, &first(), &[]);
    not_a_version.op_type = "add-item".to_string();
    store.receive(&versions, 0, &not_a_version).unwrap();
    assert!(store.versions().unwrap().is_empty());
    let mut malformed = version("o2", AUTHOR, 1, &first(), &[]);
    malformed.payload = json!({ "bundle": "short", "rules": "short" });
    store.receive(&versions, 1, &malformed).unwrap();
    assert!(store.versions().unwrap().is_empty());
    assert!(store.writing_version().unwrap().is_none());

    // Nobody but the author can even prepare one.
    let fresh = self::store(first());
    let mine = tool_node::Version {
        hash: String::new(),
        bundle: pinned_bundle(&first(), 0),
        rules: first().rules_hash().to_hex().to_string(),
        era: 0,
    };
    assert!(matches!(
        fresh.prepare_version(ANNA, &mine),
        Err(NodeError::Rejected(Rejection::Version(_)))
    ));
    assert!(fresh.prepare_version(AUTHOR, &mine).is_ok());
}

#[test]
fn a_tools_versions_begin_with_the_bundle_it_began_as() {
    let original = pinned_bundle(&first(), 0);
    let another_app = "b".repeat(64);
    let rules = first().rules_hash().to_hex().to_string();
    let pinning = |hash: &str, seq: u64, bundle: &str| {
        let mut version = version(hash, AUTHOR, seq, &first(), &[]);
        version.payload = json!({ "bundle": bundle, "rules": rules });
        version
    };

    // Not even the author begins another tool in this one's network: a
    // first version that pins another bundle is refused, and so is whatever
    // comes after it.
    let hijacked = store(first());
    let versions = hijacked.versions_topic().unwrap().id;
    hijacked
        .receive(&versions, 0, &pinning("x0", 0, &another_app))
        .unwrap();
    hijacked
        .receive(&versions, 1, &pinning("x1", 1, &original))
        .unwrap();
    assert!(hijacked.versions().unwrap().is_empty());
    assert!(hijacked.writing_version().unwrap().is_none());

    // A later version waits for the first one, then stands.
    let store = self::store(first());
    store
        .receive(&versions, 1, &pinning("v2", 1, &another_app))
        .unwrap();
    assert!(store.versions().unwrap().is_empty());
    store
        .receive(&versions, 0, &pinning("v1", 0, &original))
        .unwrap();
    let published: Vec<String> = store
        .versions()
        .unwrap()
        .into_iter()
        .map(|version| version.hash)
        .collect();
    assert_eq!(published, vec!["v1", "v2"]);

    // A device that runs a later version asks the same of the first one.
    let later = self::store(stricter());
    later
        .receive(
            &versions,
            0,
            &pinning("x0", 0, &pinned_bundle(&stricter(), 1)),
        )
        .unwrap();
    assert!(later.versions().unwrap().is_empty());

    // The author's own device does not publish another beginning either.
    let fresh = self::store(first());
    let mut mine = tool_node::Version {
        hash: String::new(),
        bundle: another_app,
        rules,
        era: 0,
    };
    assert!(matches!(
        fresh.prepare_version(AUTHOR, &mine),
        Err(NodeError::Rejected(Rejection::Version(_)))
    ));
    mine.bundle = original;
    assert!(fresh.prepare_version(AUTHOR, &mine).is_ok());
}

#[test]
fn the_versions_topic_is_not_one_of_the_tools() {
    let store = store(first());
    release(&store, "v1", 0, &first(), &[]);
    items(&store);
    let listed: Vec<String> = store
        .topics()
        .unwrap()
        .into_iter()
        .map(|t| t.topic_type)
        .collect();
    assert_eq!(listed, vec!["items"]);
    let versions = store.versions_topic().unwrap().id;
    // A tool can't write a version as if it were one of its operations.
    let forged = store.prepare(&versions, AUTHOR, "version", &json!({}));
    assert!(matches!(forged, Err(NodeError::UnknownTopic(_))));
    assert!(store.topic("$versions", "").is_err());
}

#[test]
fn nothing_is_written_or_read_until_a_version_has_its_rules() {
    let store = store(first());
    let topic = items(&store);
    let unready = store.prepare(&topic, ANNA, "add-item", &json!({ "text": "pa" }));
    assert!(matches!(unready, Err(NodeError::NoVersion)));

    // An operation that arrives before a version with its rules waits.
    store
        .receive(&topic, 0, &add_item("a1", 0, "pa", &rules(&first()), &[]))
        .unwrap();
    assert!(hashes(&store, &topic).is_empty());
    release(&store, "v1", 0, &first(), &[]);
    assert_eq!(hashes(&store, &topic), vec!["a1"]);

    let prepared = store
        .prepare(&topic, ANNA, "add-item", &json!({ "text": "ous" }))
        .unwrap();
    assert_eq!(prepared.rules, rules(&first()));
    assert_eq!(prepared.deps, vec!["a1".to_string()]);
}

#[test]
fn an_operation_must_name_rules_the_author_published() {
    let store = store(first());
    release(&store, "v1", 0, &first(), &[]);
    let topic = items(&store);
    let ours = rules(&first());
    store
        .receive(&topic, 0, &add_item("a1", 0, "pa", &ours, &[]))
        .unwrap();
    // No rules at all: refused for good, and what builds on it too.
    let mut unnamed = add_item("b1", 0, "pa", "", &[]);
    unnamed.author = "someone".to_string();
    store.receive(&topic, 0, &unnamed).unwrap();
    let mut later = add_item("b2", 1, "pa", &ours, &["b1"]);
    later.author = "someone".to_string();
    store.receive(&topic, 1, &later).unwrap();
    // Rules no version has: it waits, in case one comes.
    let mut misnamed = add_item("c1", 0, "pa", &rules(&stricter()), &[]);
    misnamed.author = "someone else".to_string();
    store.receive(&topic, 0, &misnamed).unwrap();
    assert_eq!(hashes(&store, &topic), vec!["a1"]);
}

#[test]
fn each_operation_is_judged_by_the_rules_it_names() {
    let store = store(stricter());
    release(&store, "v1", 0, &first(), &[]);
    release(&store, "v2", 1, &stricter(), &["v1"]);
    let topic = items(&store);
    let long = "un text ben llarg";
    // Written under the first rules, which took any text: still valid.
    store
        .receive(&topic, 0, &add_item("a1", 0, long, &rules(&first()), &[]))
        .unwrap();
    assert_eq!(hashes(&store, &topic), vec!["a1"]);
    // The same under today's rules is refused.
    store
        .receive(
            &topic,
            1,
            &add_item("a2", 1, long, &rules(&stricter()), &["a1"]),
        )
        .unwrap();
    assert_eq!(hashes(&store, &topic), vec!["a1"]);
    // A tool tells them apart by the rules each was written under.
    let read = store.logs(&topic).unwrap().remove(0).ops.remove(0);
    assert_eq!(read.rules, rules(&first()));
    assert_eq!(
        stricter().earlier_rules().collect::<Vec<_>>(),
        vec![read.rules.as_str()]
    );
    // What this device writes is under its own bundle's rules.
    let refused = store.prepare(&topic, ANNA, "add-item", &json!({ "text": long }));
    assert!(matches!(
        refused,
        Err(NodeError::Rejected(Rejection::Validation(_)))
    ));
    let prepared = store
        .prepare(&topic, ANNA, "add-item", &json!({ "text": "pa" }))
        .unwrap();
    assert_eq!(prepared.rules, rules(&stricter()));
}

#[test]
fn a_new_look_changes_nothing_about_the_data() {
    let store = store(first());
    release(&store, "v1", 0, &first(), &[]);
    release(&store, "v2", 1, &restyled(), &["v1"]);
    let topic = items(&store);
    // This device still has the first look: what the new one writes names
    // the same rules, and is read.
    assert_eq!(rules(&restyled()), rules(&first()));
    store
        .receive(
            &topic,
            0,
            &add_item("a1", 0, "pa", &rules(&restyled()), &[]),
        )
        .unwrap();
    assert_eq!(hashes(&store, &topic), vec!["a1"]);
    let versions = store.versions().unwrap();
    assert_eq!((versions[0].era, versions[1].era), (0, 0));
}

#[test]
fn what_newer_rules_made_waits_for_the_bundle_that_carries_them() {
    let database_file = tempfile::tempdir().unwrap();
    let path = database_file.path().join("data.db");
    let topic = {
        let store = ToolStore::new(first(), Database::open(&path).unwrap()).unwrap();
        release(&store, "v1", 0, &first(), &[]);
        release(&store, "v2", 1, &stricter(), &["v1"]);
        let topic = items(&store);
        store
            .receive(&topic, 0, &add_item("a1", 0, "pa", &rules(&first()), &[]))
            .unwrap();
        // Written under rules this device's bundle does not carry.
        store
            .receive(
                &topic,
                1,
                &add_item("a2", 1, "ous", &rules(&stricter()), &["a1"]),
            )
            .unwrap();
        assert_eq!(hashes(&store, &topic), vec!["a1"]);
        // It keeps writing under its own rules, building on what it reads.
        let prepared = store
            .prepare(
                &topic,
                ANNA,
                "add-item",
                &json!({ "text": "un text llarg" }),
            )
            .unwrap();
        assert_eq!(prepared.rules, rules(&first()));
        assert_eq!(prepared.deps, vec!["a1".to_string()]);
        topic
    };
    // The device moves to the new version's bundle: what waited is judged.
    let store = ToolStore::new(stricter(), Database::open(&path).unwrap()).unwrap();
    assert_eq!(hashes(&store, &topic), vec!["a1", "a2"]);
}

#[test]
fn nothing_builds_on_what_later_rules_made() {
    let store = store(stricter());
    release(&store, "v1", 0, &first(), &[]);
    release(&store, "v2", 1, &stricter(), &["v1"]);
    let topic = items(&store);
    let (old, new) = (rules(&first()), rules(&stricter()));
    store
        .receive(&topic, 0, &add_item("a1", 0, "pa", &new, &[]))
        .unwrap();
    // Under the first rules, on top of something the later ones accepted:
    // tightened rules can't be got around by writing under the old ones.
    let mut builds_on_later = add_item("b1", 0, "ous", &old, &["a1"]);
    builds_on_later.author = "bernat".to_string();
    store.receive(&topic, 0, &builds_on_later).unwrap();
    assert_eq!(hashes(&store, &topic), vec!["a1"]);
    // Nor does its own author go back to the first rules after it.
    store
        .receive(&topic, 1, &add_item("a2", 1, "ous", &old, &[]))
        .unwrap();
    assert_eq!(hashes(&store, &topic), vec!["a1"]);
    // Side by side with it is fine: someone still on the old version.
    let mut beside = add_item("c1", 0, "un text ben llarg", &old, &[]);
    beside.author = "carme".to_string();
    store.receive(&topic, 0, &beside).unwrap();
    assert_eq!(hashes(&store, &topic), vec!["a1", "c1"]);
}

#[test]
fn rules_that_were_replaced_do_not_come_back() {
    let store = store(stricter());
    release(&store, "v1", 0, &first(), &[]);
    release(&store, "v2", 1, &stricter(), &["v1"]);
    let versions = store.versions_topic().unwrap().id;

    // The first rules again, as they were: each set of rules has one place
    // in the tool's past, which is how an operation's rules say when it was
    // written. Not even a bundle can be made of it.
    let came_back = ToolBundle::new(list_files(ANY_TEXT, "<h1>Hola</h1>"))
        .unwrap()
        .as_version_after(&stricter())
        .unwrap()
        .compile();
    assert!(came_back.is_err());
    let mut again = version("v3", AUTHOR, 2, &first(), &["v2"]);
    again.payload = json!({ "bundle": "c".repeat(64), "rules": rules(&first()) });
    store.receive(&versions, 2, &again).unwrap();
    assert_eq!(store.versions().unwrap().len(), 2);

    // The author's own device does not publish it either.
    let fresh = self::store(stricter());
    release(&fresh, "v1", 0, &first(), &[]);
    release(&fresh, "v2", 1, &stricter(), &["v1"]);
    let mut mine = tool_node::Version {
        hash: String::new(),
        bundle: "c".repeat(64),
        rules: rules(&first()),
        era: 0,
    };
    assert!(matches!(
        fresh.prepare_version(AUTHOR, &mine),
        Err(NodeError::Rejected(Rejection::Version(_)))
    ));
    // The rules it has now, with another look, are no change of rules.
    mine.rules = rules(&stricter());
    assert!(fresh.prepare_version(AUTHOR, &mine).is_ok());
    release(&fresh, "v3", 2, &stricter(), &["v2"]);
    let published = fresh.versions().unwrap();
    assert_eq!(published.len(), 3);
    assert_eq!((published[1].era, published[2].era), (1, 1));
}

#[test]
fn a_tool_that_is_nobodys_has_no_versions() {
    let nobodys = Arc::new(
        ToolBundle::new(list_files(ANY_TEXT, "<h1>Hola</h1>"))
            .unwrap()
            .compile()
            .unwrap(),
    );
    let store = store(nobodys);
    assert!(store.versions_topic().is_none());
    let topic = items(&store);
    assert!(matches!(
        store.prepare(&topic, ANNA, "add-item", &json!({ "text": "pa" })),
        Err(NodeError::NoVersion)
    ));
}
