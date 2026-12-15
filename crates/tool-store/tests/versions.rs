//! A tool's versions: only its author publishes them, they begin with the
//! rules the tool's genesis names, every operation is
//! judged by the rules it names once a version has them, and nothing builds
//! on what was written after a later change of the rules. Anyone else asks
//! for changes there, which a version may accept.

use std::{collections::BTreeMap, sync::Arc};

use serde_json::json;
use tool::{Tool, ToolBundle};
use tool_store::{Database, Op, Rejection, RequestState, StoreError, ToolStore, TopicId};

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
            .compile()
            .unwrap(),
    )
}

fn after(previous: &Tool, validate: &str, title: &str) -> Arc<Tool> {
    Arc::new(
        ToolBundle::new(list_files(validate, title))
            .unwrap()
            .as_version_after(previous)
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
    tool.rules_hash().to_string()
}

fn store(tool: Arc<Tool>) -> ToolStore {
    ToolStore::new(tool, Database::open_in_memory().unwrap()).unwrap()
}

fn version(hash: &str, author: &str, seq: u64, tool: &Tool, deps: &[&str]) -> Op {
    Op {
        hash: hash.to_string(),
        author: author.to_string(),
        timestamp: seq,
        op_type: "version".to_string(),
        payload: json!({ "bundle": tool.bundle().hash(), "rules": tool.rules_hash() }),
        deps: deps.iter().map(|dep| dep.to_string()).collect(),
        blobs: vec![tool::BlobHash::from(*tool.bundle().hash().as_bytes())],
        rules: String::new(),
    }
}

/// Publishes `tool` as the author's version number `seq`, called `hash`.
fn release(store: &ToolStore, hash: &str, seq: u64, tool: &Tool, deps: &[&str]) {
    let versions = store.versions_topic_id();
    store
        .receive(&versions, seq, &version(hash, AUTHOR, seq, tool, deps))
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
        blobs: Vec::new(),
        rules: under.to_string(),
    }
}

fn items(store: &ToolStore) -> TopicId {
    store.operations.topic("items", "").unwrap().id
}

fn hashes(store: &ToolStore, topic: &TopicId) -> Vec<String> {
    let mut hashes: Vec<String> = store
        .operations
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
    let versions = store.versions_topic_id();
    // Someone else's version, and things that are not versions.
    store
        .receive(&versions, 0, &version("x1", ANNA, 0, &first(), &[]))
        .unwrap();
    let mut not_a_version = version("o1", AUTHOR, 0, &first(), &[]);
    not_a_version.op_type = "add-item".to_string();
    store.receive(&versions, 0, &not_a_version).unwrap();
    assert!(store.versions.published().unwrap().is_empty());
    let mut malformed = version("o2", AUTHOR, 1, &first(), &[]);
    malformed.payload = json!({ "bundle": "short", "rules": "short" });
    store.receive(&versions, 1, &malformed).unwrap();
    assert!(store.versions.published().unwrap().is_empty());
    assert!(!store.versions.can_write().unwrap());

    // Nobody but the author can even prepare one.
    let fresh = self::store(first());
    let mine = tool_store::VersionOp::Version {
        bundle: "b".repeat(64).parse().unwrap(),
        rules: first().rules_hash(),
        accepts: None,
    };
    assert!(matches!(
        fresh.versions.validate_draft(ANNA, &mine),
        Err(StoreError::Rejected(Rejection::Version(_)))
    ));
    assert!(fresh.versions.validate_draft(AUTHOR, &mine).is_ok());
}

#[test]
fn a_tools_versions_begin_with_the_rules_its_genesis_names() {
    let with_rules = |hash: &str, seq: u64, rules: &Tool| {
        let mut version = version(hash, AUTHOR, seq, &first(), &[]);
        version.payload["rules"] = json!(self::rules(rules));
        version
    };

    // Not even the author begins the tool another way in its network: a
    // first version with other rules is refused, and so is whatever comes
    // after it.
    let hijacked = store(first());
    let versions = hijacked.versions_topic_id();
    hijacked
        .receive(&versions, 0, &with_rules("x0", 0, &stricter()))
        .unwrap();
    hijacked
        .receive(&versions, 1, &with_rules("x1", 1, &first()))
        .unwrap();
    assert!(hijacked.versions.published().unwrap().is_empty());
    assert!(!hijacked.versions.can_write().unwrap());

    // A later version waits for the first one, then stands.
    let store = self::store(first());
    store
        .receive(&versions, 1, &with_rules("v2", 1, &stricter()))
        .unwrap();
    assert!(store.versions.published().unwrap().is_empty());
    store
        .receive(&versions, 0, &with_rules("v1", 0, &first()))
        .unwrap();
    let published: Vec<String> = store
        .versions
        .published()
        .unwrap()
        .into_iter()
        .map(|version| version.hash)
        .collect();
    assert_eq!(published, vec!["v1", "v2"]);

    // A device that runs a later version asks the same of the first one:
    // every version's bundle carries the genesis as it was written.
    assert_eq!(stricter().genesis(), first().genesis());
    let later = self::store(stricter());
    later
        .receive(&versions, 0, &with_rules("x0", 0, &stricter()))
        .unwrap();
    assert!(later.versions.published().unwrap().is_empty());

    // The author's own device does not begin it another way either.
    let fresh = self::store(first());
    let mut mine = tool_store::VersionOp::Version {
        bundle: "b".repeat(64).parse().unwrap(),
        rules: stricter().rules_hash(),
        accepts: None,
    };
    assert!(matches!(
        fresh.versions.validate_draft(AUTHOR, &mine),
        Err(StoreError::Rejected(Rejection::Version(_)))
    ));
    let tool_store::VersionOp::Version { rules, .. } = &mut mine else {
        unreachable!()
    };
    *rules = first().rules_hash();
    assert!(fresh.versions.validate_draft(AUTHOR, &mine).is_ok());
}

#[test]
fn the_versions_topic_is_not_one_of_the_tools() {
    let store = store(first());
    release(&store, "v1", 0, &first(), &[]);
    items(&store);
    let listed: Vec<String> = store
        .operations
        .topics()
        .unwrap()
        .into_iter()
        .map(|t| t.topic_type)
        .collect();
    assert_eq!(listed, vec!["items"]);
    let versions = store.versions_topic_id();
    // A tool can't write a version as if it were one of its operations.
    let forged = store
        .operations
        .prepare(&versions, AUTHOR, "version", &json!({}), &[]);
    assert!(matches!(forged, Err(StoreError::UnknownTopic(_))));
    assert!(store.operations.topic("$versions", "").is_err());
}

#[test]
fn nothing_is_written_or_read_until_a_version_has_its_rules() {
    let store = store(first());
    let topic = items(&store);
    let unready = store
        .operations
        .prepare(&topic, ANNA, "add-item", &json!({ "text": "pa" }), &[]);
    assert!(matches!(unready, Err(StoreError::NoVersion)));

    // An operation that arrives before a version with its rules waits.
    store
        .receive(&topic, 0, &add_item("a1", 0, "pa", &rules(&first()), &[]))
        .unwrap();
    assert!(hashes(&store, &topic).is_empty());
    release(&store, "v1", 0, &first(), &[]);
    assert_eq!(hashes(&store, &topic), vec!["a1"]);

    let prepared = store
        .operations
        .prepare(&topic, ANNA, "add-item", &json!({ "text": "ous" }), &[])
        .unwrap();
    assert_eq!(prepared, vec!["a1".to_string()]);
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
    let read = store
        .operations
        .logs(&topic)
        .unwrap()
        .remove(0)
        .ops
        .remove(0);
    assert_eq!(read.rules, rules(&first()));
    assert_eq!(
        stricter().earlier_rules().collect::<Vec<_>>(),
        vec![read.rules.parse().unwrap()]
    );
    // What this device writes is under its own bundle's rules.
    let refused = store
        .operations
        .prepare(&topic, ANNA, "add-item", &json!({ "text": long }), &[]);
    assert!(matches!(
        refused,
        Err(StoreError::Rejected(Rejection::Rules(_)))
    ));
    assert!(
        store
            .operations
            .prepare(&topic, ANNA, "add-item", &json!({ "text": "pa" }), &[])
            .is_ok()
    );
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
    let versions = store.versions.published().unwrap();
    assert_eq!(versions[0].rules, versions[1].rules);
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
            .operations
            .prepare(
                &topic,
                ANNA,
                "add-item",
                &json!({ "text": "un text llarg" }),
                &[],
            )
            .unwrap();
        assert_eq!(prepared, vec!["a1".to_string()]);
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
    let versions = store.versions_topic_id();

    // The first rules again, as they were: each set of rules has one place
    // in the tool's past, which is how an operation's rules say when it was
    // written. Not even a bundle can be made of it.
    let came_back = ToolBundle::new(list_files(ANY_TEXT, "<h1>Hola</h1>"))
        .unwrap()
        .as_version_after(&stricter())
        .compile();
    assert!(came_back.is_err());
    let mut again = version("v3", AUTHOR, 2, &first(), &["v2"]);
    again.payload = json!({ "bundle": "c".repeat(64), "rules": rules(&first()) });
    store.receive(&versions, 2, &again).unwrap();
    assert_eq!(store.versions.published().unwrap().len(), 2);

    // The author's own device does not publish it either.
    let fresh = self::store(stricter());
    release(&fresh, "v1", 0, &first(), &[]);
    release(&fresh, "v2", 1, &stricter(), &["v1"]);
    let mut mine = tool_store::VersionOp::Version {
        bundle: "c".repeat(64).parse().unwrap(),
        rules: first().rules_hash(),
        accepts: None,
    };
    assert!(matches!(
        fresh.versions.validate_draft(AUTHOR, &mine),
        Err(StoreError::Rejected(Rejection::Version(_)))
    ));
    // The rules it has now, with another look, are no change of rules.
    let tool_store::VersionOp::Version { rules, .. } = &mut mine else {
        unreachable!()
    };
    *rules = stricter().rules_hash();
    assert!(fresh.versions.validate_draft(AUTHOR, &mine).is_ok());
    release(&fresh, "v3", 2, &stricter(), &["v2"]);
    let published = fresh.versions.published().unwrap();
    assert_eq!(published.len(), 3);
    assert_eq!(published[1].rules, published[2].rules);
}

fn change_request(hash: &str, author: &str, seq: u64, based_on: &str, deps: &[&str]) -> Op {
    Op {
        hash: hash.to_string(),
        author: author.to_string(),
        timestamp: 100 + seq,
        op_type: "change-request".to_string(),
        payload: json!({
            "bundle": "c".repeat(64),
            "rules": rules(&first()),
            "basedOn": based_on,
        }),
        deps: deps.iter().map(|dep| dep.to_string()).collect(),
        blobs: vec!["c".repeat(64).parse().unwrap()],
        rules: String::new(),
    }
}

#[test]
fn anyone_but_the_author_asks_for_changes() {
    let store = store(first());
    release(&store, "v1", 0, &first(), &[]);
    let versions = store.versions_topic_id();
    let receive = |seq: u64, op: &Op| store.receive(&versions, seq, op).unwrap();
    let open = || -> Vec<String> {
        let requests = store.versions.change_requests().unwrap();
        requests
            .into_iter()
            .filter(|request| request.state == RequestState::Waiting)
            .map(|request| request.hash)
            .collect()
    };

    receive(0, &change_request("r1", ANNA, 0, "v1", &["v1"]));
    let requests = store.versions.change_requests().unwrap();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].author, ANNA);
    assert_eq!(requests[0].based_on, "v1");

    // Not made on a version, or saying what it changes.
    receive(0, &change_request("x1", "bernat", 0, "r1", &["r1"]));
    let mut wordy = change_request("x3", "dolors", 0, "v1", &["v1"]);
    wordy.payload["summary"] = json!("Botons més grans");
    receive(0, &wordy);
    let mut unhashed = change_request("x4", "enric", 0, "v1", &["v1"]);
    unhashed.payload["bundle"] = json!("short");
    receive(0, &unhashed);
    assert_eq!(open(), vec!["r1"]);

    // Asking is not publishing: the tool's versions are still the author's.
    assert_eq!(store.versions.published().unwrap().len(), 1);

    // A version that takes a request in closes it.
    let mut accepting = version("v2", AUTHOR, 1, &restyled(), &["v1", "r1"]);
    accepting.payload["accepts"] = json!("r1");
    receive(1, &accepting);
    let published = store.versions.published().unwrap();
    assert_eq!(published.len(), 2);
    assert_eq!(published[1].accepts.as_deref(), Some("r1"));
    assert!(open().is_empty());

    // Before anything is signed, too.
    let mut mine = tool_store::VersionOp::ChangeRequest {
        bundle: "c".repeat(64).parse().unwrap(),
        rules: first().rules_hash(),
        based_on: "v2".to_string(),
    };
    store.versions.validate_draft("ferran", &mine).unwrap();
    let tool_store::VersionOp::ChangeRequest { based_on, .. } = &mut mine else {
        unreachable!()
    };
    *based_on = "r1".to_string();
    assert!(matches!(
        store.versions.validate_draft("ferran", &mine),
        Err(StoreError::Rejected(Rejection::Version(_)))
    ));
}

#[test]
fn the_author_publishes_versions_and_does_not_ask() {
    let store = store(first());
    release(&store, "v1", 0, &first(), &[]);
    let versions = store.versions_topic_id();
    store
        .receive(&versions, 0, &change_request("r1", ANNA, 0, "v1", &["v1"]))
        .unwrap();

    // A version can only accept a change request it builds on.
    let mut nothing = tool_store::VersionOp::Version {
        bundle: restyled().bundle().hash(),
        rules: restyled().rules_hash(),
        accepts: Some("v1".to_string()),
    };
    assert!(matches!(
        store.versions.validate_draft(AUTHOR, &nothing),
        Err(StoreError::Rejected(Rejection::Version(_)))
    ));
    let tool_store::VersionOp::Version { accepts, .. } = &mut nothing else {
        unreachable!()
    };
    *accepts = Some("r1".to_string());
    store.versions.validate_draft(AUTHOR, &nothing).unwrap();

    // The author's own request is refused, and so is a version of theirs
    // that accepts what is not a request.
    let own = tool_store::VersionOp::ChangeRequest {
        bundle: "c".repeat(64).parse().unwrap(),
        rules: first().rules_hash(),
        based_on: "v1".to_string(),
    };
    assert!(matches!(
        store.versions.validate_draft(AUTHOR, &own),
        Err(StoreError::Rejected(Rejection::Version(_)))
    ));
    let mut accepts_a_version = version("v2", AUTHOR, 1, &restyled(), &["v1", "r1"]);
    accepts_a_version.payload["accepts"] = json!("v1");
    store.receive(&versions, 1, &accepts_a_version).unwrap();
    assert_eq!(store.versions.published().unwrap().len(), 1);
    assert_eq!(store.versions.change_requests().unwrap().len(), 1);
}

fn decline(hash: &str, author: &str, seq: u64, declines: &str, deps: &[&str]) -> Op {
    Op {
        hash: hash.to_string(),
        author: author.to_string(),
        timestamp: seq,
        op_type: "decline".to_string(),
        payload: json!({ "declines": declines }),
        deps: deps.iter().map(|dep| dep.to_string()).collect(),
        blobs: Vec::new(),
        rules: String::new(),
    }
}

#[test]
fn the_author_answers_each_request_once() {
    let store = store(first());
    release(&store, "v1", 0, &first(), &[]);
    let versions = store.versions_topic_id();
    let receive = |seq: u64, op: &Op| store.receive(&versions, seq, op).unwrap();
    receive(0, &change_request("r1", ANNA, 0, "v1", &["v1"]));
    receive(0, &change_request("r2", "bernat", 0, "v1", &["v1"]));
    let state = |hash: &str| {
        let requests = store.versions.change_requests().unwrap();
        requests
            .into_iter()
            .find(|request| request.hash == hash)
            .unwrap()
            .state
    };

    // Only the author declines, and only a request it builds on.
    receive(1, &decline("d0", ANNA, 1, "r1", &["r1"]));
    assert!(matches!(
        store.versions.validate_draft(
            AUTHOR,
            &tool_store::VersionOp::Decline {
                declines: "v1".to_string()
            }
        ),
        Err(StoreError::Rejected(Rejection::Version(_)))
    ));
    assert_eq!(state("r1"), RequestState::Waiting);

    receive(1, &decline("d1", AUTHOR, 1, "r1", &["v1", "r1"]));
    assert_eq!(state("r1"), RequestState::Declined);
    assert_eq!(state("r2"), RequestState::Waiting);

    // A declined request can't be accepted, nor declined again.
    let mut accepting = version("v2", AUTHOR, 2, &restyled(), &["d1", "r1"]);
    accepting.payload["accepts"] = json!("r1");
    receive(2, &accepting);
    assert_eq!(store.versions.published().unwrap().len(), 1);
    assert!(matches!(
        store.versions.validate_draft(
            AUTHOR,
            &tool_store::VersionOp::Decline {
                declines: "r1".to_string()
            }
        ),
        Err(StoreError::Rejected(Rejection::Version(_)))
    ));

    // An accepted one can't be declined.
    let store = self::store(first());
    release(&store, "v1", 0, &first(), &[]);
    let receive = |seq: u64, op: &Op| store.receive(&versions, seq, op).unwrap();
    receive(0, &change_request("r1", ANNA, 0, "v1", &["v1"]));
    let mut accepting = version("v2", AUTHOR, 1, &restyled(), &["v1", "r1"]);
    accepting.payload["accepts"] = json!("r1");
    receive(1, &accepting);
    receive(2, &decline("d1", AUTHOR, 2, "r1", &["v2"]));
    let requests = store.versions.change_requests().unwrap();
    assert_eq!(requests[0].state, RequestState::Accepted);
    assert_eq!(store.versions.published().unwrap().len(), 2);
}

#[test]
fn a_tool_that_is_nobodys_has_no_data() {
    let nobodys = Arc::new(
        ToolBundle::new(list_files(ANY_TEXT, "<h1>Hola</h1>"))
            .unwrap()
            .compile()
            .unwrap(),
    );
    let opened = ToolStore::new(nobodys, Database::open_in_memory().unwrap());
    assert!(matches!(opened, Err(StoreError::NobodysTool)));
}

#[test]
fn a_topic_type_the_rules_dropped_can_not_be_opened() {
    let dir = tempfile::tempdir().unwrap();
    let database = || Database::open(&dir.path().join("data.db")).unwrap();
    let store = ToolStore::new(first(), database()).unwrap();
    release(&store, "v1", 0, &first(), &[]);
    items(&store);
    drop(store);

    let mut renamed = list_files(ANY_TEXT, "<h1>Hola</h1>");
    for path in list_files(ANY_TEXT, "").keys() {
        if let Some(rest) = path.strip_prefix("topics/items/") {
            let contents = renamed.remove(path).unwrap();
            renamed.insert(format!("topics/things/{rest}"), contents);
        }
    }
    let things = Arc::new(
        ToolBundle::new(renamed)
            .unwrap()
            .as_version_after(&first())
            .compile()
            .unwrap(),
    );
    let reopened = ToolStore::new(things, database()).unwrap();
    assert!(matches!(
        reopened.operations.topic("items", ""),
        Err(StoreError::UnknownTopicType(_))
    ));
    assert!(reopened.operations.topics().unwrap().is_empty());
}

#[test]
fn a_device_wants_the_newest_bundle_and_the_requests_that_are_its_business() {
    let store = store(first());
    let versions = store.versions_topic_id();
    let wanted = |me: &str| -> Vec<(String, String)> {
        let wanted = store.versions.bundles_wanted(me).unwrap();
        wanted
            .into_iter()
            .map(|wanted| (wanted.bundle.to_string(), wanted.author))
            .collect()
    };
    let bundle_of = |tool: &Tool| (tool.bundle().hash().to_string(), AUTHOR.to_string());
    // Nothing until a version arrives.
    assert!(wanted(ANNA).is_empty());

    release(&store, "v1", 0, &first(), &[]);
    assert_eq!(wanted(ANNA), [bundle_of(&first())]);

    // A newer version's bundle takes the place of the one before it.
    release(&store, "v2", 1, &restyled(), &["v1"]);
    assert_eq!(wanted(ANNA), [bundle_of(&restyled())]);

    // A change request's bundle only reaches the tool's author and whoever
    // asked.
    let request = change_request("r1", ANNA, 0, "v2", &["v2"]);
    store.receive(&versions, 0, &request).unwrap();
    let requested = ("c".repeat(64), ANNA.to_string());
    assert_eq!(wanted(ANNA), [bundle_of(&restyled()), requested.clone()]);
    assert_eq!(wanted(AUTHOR), [bundle_of(&restyled()), requested]);
    assert_eq!(wanted("bernat"), [bundle_of(&restyled())]);
}

#[test]
fn every_operation_taken_in_is_counted_valid_yet_or_not() {
    let store = store(first());
    let taken_in = store.taken_in();
    let topic = items(&store);
    // Waits for a version with its rules.
    let waiting = add_item("a1", 0, "pa", &rules(&first()), &[]);
    store.receive(&topic, 0, &waiting).unwrap();
    assert!(hashes(&store, &topic).is_empty());
    assert_eq!(*taken_in.borrow(), 1);

    release(&store, "v1", 0, &first(), &[]);
    assert_eq!(hashes(&store, &topic), ["a1"]);
    assert_eq!(*taken_in.borrow(), 2);
}

#[test]
fn what_a_device_stored_is_remembered_with_its_type_and_its_private_topic() {
    let store = store(first());
    let plain = tool::BlobHash::of(b"a picture");
    let encrypted = tool::BlobHash::of(b"a secret picture");
    let secrets = TopicId::from([7; 32]);
    assert_eq!(store.stored_blobs.get(&plain).unwrap(), None);

    let in_the_open = tool_store::StoredBlob {
        mime: "image/png".to_string(),
        private_topic: None,
    };
    let for_the_topic = tool_store::StoredBlob {
        mime: "image/jpeg".to_string(),
        private_topic: Some(secrets),
    };
    store.stored_blobs.remember(&plain, &in_the_open).unwrap();
    store
        .stored_blobs
        .remember(&encrypted, &for_the_topic)
        .unwrap();
    assert_eq!(store.stored_blobs.get(&plain).unwrap(), Some(in_the_open));
    assert_eq!(
        store.stored_blobs.get(&encrypted).unwrap(),
        Some(for_the_topic)
    );
}
