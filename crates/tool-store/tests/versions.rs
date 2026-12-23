//! A tool's versions: only its author publishes them, they begin with the
//! rules the tool's genesis names, every operation is validated by the rules
//! it names once a version has them, and nothing builds on what was written
//! after a later change of the rules. Anyone else asks for changes there,
//! which a version may accept.

mod fixtures;

use std::{collections::BTreeMap, sync::Arc};

use fixtures::whole_logs;
use serde_json::json;
use tool::{
    Author, BundleHash, GenesisNonce, Op, OpHash, RulesHash, Tool, ToolBundle, TopicId, WrittenOp,
    rules, ui,
};
use tool_store::{
    Database, OwnPreviousOp, ReceivedOp, ReceivedVersionOp, Rejection, RequestState, StoreError,
    StoreEvent, ToolStore, VersionOp,
};

/// Who made the list.
const AUTHOR: &str = "the author";
const ANNA: &str = "anna";

/// Whoever goes by this name.
fn author(name: &str) -> Author {
    Author::stand_in(name)
}

/// The operation these tests call by this name.
fn op_hash(name: &str) -> OpHash {
    OpHash::of(name.as_bytes())
}

/// The operations these tests call by these names, in the order of their
/// hashes.
fn op_hashes(names: &[&str]) -> Vec<OpHash> {
    let mut hashes: Vec<OpHash> = names.iter().map(|name| op_hash(name)).collect();
    hashes.sort();
    hashes
}

/// The bundle of an edit nobody has the files of.
fn edited_bundle() -> BundleHash {
    BundleHash::of(b"an edited bundle")
}

fn list_files(validate: &str, title: &str) -> BTreeMap<String, Vec<u8>> {
    [
        (ui!("icon.svg"), "<svg/>"),
        (ui!("index.html"), title),
        (rules!("items/topic.json"), r#"{ "private": false }"#),
        (
            rules!("items/ops/add-item/schema.json"),
            r#"{ "type": "object", "required": ["text"] }"#,
        ),
        (rules!("items/ops/add-item/validate.js"), validate),
        (
            rules!("items/ops/remove-item/schema.json"),
            r#"{ "type": "object", "required": ["item"] }"#,
        ),
        (
            rules!("items/ops/remove-item/validate.js"),
            "export function validate(op, ctx) { return ctx.get(op.payload.item).type === 'add-item'; }",
        ),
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
            .made_by(author(AUTHOR), GenesisNonce::from([0; 16]))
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
fn rules(tool: &Tool) -> RulesHash {
    tool.rules_hash()
}

fn store(tool: Arc<Tool>) -> ToolStore {
    ToolStore::new(tool, Database::open_in_memory().unwrap()).unwrap()
}

/// What `by` publishes in the versions topic at `seq` in their log, called
/// `hash`.
fn in_versions(hash: &str, by: &str, seq: u64, op: VersionOp) -> ReceivedVersionOp {
    ReceivedVersionOp {
        hash: op_hash(hash),
        author: author(by),
        seq,
        timestamp: seq,
        op,
    }
}

fn version_of(tool: &Tool) -> VersionOp {
    VersionOp::Version {
        name: "Compra".to_string(),
        bundle: tool.bundle().hash(),
        rules: tool.rules_hash(),
        accepts: None,
    }
}

fn version(hash: &str, by: &str, seq: u64, tool: &Tool) -> ReceivedVersionOp {
    in_versions(hash, by, seq, version_of(tool))
}

/// A version of `tool` that takes in the change request called `request`.
fn accepting(hash: &str, seq: u64, tool: &Tool, request: &str) -> ReceivedVersionOp {
    let accepting = VersionOp::Version {
        name: "Compra".to_string(),
        bundle: tool.bundle().hash(),
        rules: tool.rules_hash(),
        accepts: Some(op_hash(request)),
    };
    in_versions(hash, AUTHOR, seq, accepting)
}

/// Publishes `tool` as the author's version number `seq`, called `hash`.
fn release(store: &ToolStore, hash: &str, seq: u64, tool: &Tool) {
    store
        .receive_version(&version(hash, AUTHOR, seq, tool))
        .unwrap();
}

/// What Anna adds at `seq` in her log, called `hash`, written under the
/// rules `under`.
fn add_item(hash: &str, seq: u64, text: &str, under: RulesHash) -> ReceivedOp {
    ReceivedOp {
        seq,
        op: Op {
            hash: op_hash(hash),
            timestamp: seq,
            written: WrittenOp {
                author: author(ANNA),
                op_type: "add-item".to_string(),
                payload: json!({ "text": text }),
                blobs: Vec::new(),
                rules: under,
            },
        },
    }
}

fn items(store: &ToolStore) -> TopicId {
    store.topics.topic("items", "").unwrap().id()
}

fn hashes(store: &ToolStore, topic: &TopicId) -> Vec<OpHash> {
    let mut hashes: Vec<OpHash> = whole_logs(store, topic)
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
    store
        .receive_version(&version("x1", ANNA, 0, &first()))
        .unwrap();
    assert!(store.versions.published().unwrap().is_empty());
    assert!(!store.versions.can_write().unwrap());

    // Nobody but the author can even prepare one.
    let fresh = self::store(first());
    let mine = version_of(&first());
    assert!(matches!(
        fresh.versions.validate_draft(&author(ANNA), &mine),
        Err(StoreError::Rejected(Rejection::Version(_)))
    ));
    assert!(
        fresh
            .versions
            .validate_draft(&author(AUTHOR), &mine)
            .is_ok()
    );
}

#[test]
fn a_tools_versions_begin_with_the_rules_its_genesis_names() {
    let with_rules = |hash: &str, seq: u64, rules: &Tool| {
        let version = VersionOp::Version {
            name: "Compra".to_string(),
            bundle: first().bundle().hash(),
            rules: rules.rules_hash(),
            accepts: None,
        };
        in_versions(hash, AUTHOR, seq, version)
    };

    // Not even the author begins the tool another way in its network: a
    // first version with other rules is refused, and so is whatever comes
    // after it.
    let hijacked = store(first());
    hijacked
        .receive_version(&with_rules("x0", 0, &stricter()))
        .unwrap();
    hijacked
        .receive_version(&with_rules("x1", 1, &first()))
        .unwrap();
    assert!(hijacked.versions.published().unwrap().is_empty());
    assert!(!hijacked.versions.can_write().unwrap());

    // A later version waits for the first one, then stands.
    let store = self::store(first());
    store
        .receive_version(&with_rules("v2", 1, &stricter()))
        .unwrap();
    assert!(store.versions.published().unwrap().is_empty());
    store
        .receive_version(&with_rules("v1", 0, &first()))
        .unwrap();
    let published: Vec<OpHash> = store
        .versions
        .published()
        .unwrap()
        .into_iter()
        .map(|version| version.hash)
        .collect();
    assert_eq!(published, vec![op_hash("v1"), op_hash("v2")]);

    // A device that runs a later version asks the same of the first one:
    // every version's bundle carries the genesis as it was written.
    assert_eq!(stricter().genesis(), first().genesis());
    let later = self::store(stricter());
    later
        .receive_version(&with_rules("x0", 0, &stricter()))
        .unwrap();
    assert!(later.versions.published().unwrap().is_empty());

    // The author's own device does not begin it another way either.
    let fresh = self::store(first());
    assert!(matches!(
        fresh
            .versions
            .validate_draft(&author(AUTHOR), &version_of(&stricter())),
        Err(StoreError::Rejected(Rejection::Version(_)))
    ));
    assert!(
        fresh
            .versions
            .validate_draft(&author(AUTHOR), &version_of(&first()))
            .is_ok()
    );
}

#[test]
fn the_versions_topic_is_not_one_of_the_tools() {
    let store = store(first());
    release(&store, "v1", 0, &first());
    items(&store);
    let listed: Vec<String> = store
        .topics
        .subscribed()
        .unwrap()
        .into_iter()
        .map(|t| t.topic_type().to_string())
        .collect();
    assert_eq!(listed, vec!["items"]);
    let versions = store.tool().versions_topic_id();
    // A tool can't write a version as if it were one of its operations.
    let forged = store.draft(&versions, &author(AUTHOR), "version", json!({}), Vec::new());
    assert!(matches!(forged, Err(StoreError::UnknownTopic(_))));
    assert!(store.topics.topic("$versions", "").is_err());
}

#[test]
fn nothing_is_written_or_read_until_a_version_has_its_rules() {
    let store = store(first());
    let topic = items(&store);
    let unready = store.draft(
        &topic,
        &author(ANNA),
        "add-item",
        json!({ "text": "pa" }),
        Vec::new(),
    );
    assert!(matches!(unready, Err(StoreError::NoVersion)));

    // An operation that arrives before a version with its rules waits.
    store
        .receive(&topic, &add_item("a1", 0, "pa", rules(&first())))
        .unwrap();
    assert!(hashes(&store, &topic).is_empty());
    release(&store, "v1", 0, &first());
    assert_eq!(hashes(&store, &topic), op_hashes(&["a1"]));

    store
        .draft(
            &topic,
            &author(ANNA),
            "add-item",
            json!({ "text": "ous" }),
            Vec::new(),
        )
        .unwrap();
}

#[test]
fn an_operation_must_name_rules_the_author_published() {
    let store = store(first());
    release(&store, "v1", 0, &first());
    let topic = items(&store);
    store
        .receive(&topic, &add_item("a1", 0, "pa", rules(&first())))
        .unwrap();
    // Rules no version has: it waits, in case one comes.
    let mut misnamed = add_item("c1", 0, "pa", rules(&stricter()));
    misnamed.op.written.author = author("someone else");
    store.receive(&topic, &misnamed).unwrap();
    assert_eq!(hashes(&store, &topic), op_hashes(&["a1"]));
}

#[test]
fn each_operation_is_validated_by_the_rules_it_names() {
    let store = store(stricter());
    release(&store, "v1", 0, &first());
    release(&store, "v2", 1, &stricter());
    let topic = items(&store);
    let long = "un text ben llarg";
    // Written under the first rules, which took any text: still valid.
    store
        .receive(&topic, &add_item("a1", 0, long, rules(&first())))
        .unwrap();
    assert_eq!(hashes(&store, &topic), op_hashes(&["a1"]));
    // The same under today's rules is refused.
    store
        .receive(&topic, &add_item("a2", 1, long, rules(&stricter())))
        .unwrap();
    assert_eq!(hashes(&store, &topic), op_hashes(&["a1"]));
    // A tool tells them apart by the rules each was written under.
    let read = whole_logs(&store, &topic).remove(0).ops.remove(0);
    assert_eq!(read.written.rules, rules(&first()));
    assert!(stricter().rules(&read.written.rules).is_some());
    // What this device writes is under its own bundle's rules.
    let draft = |by: &str, text: &str| {
        store.draft(
            &topic,
            &author(by),
            "add-item",
            json!({ "text": text }),
            Vec::new(),
        )
    };
    assert!(matches!(
        draft("pau", long),
        Err(StoreError::Rejected(Rejection::Rules(_)))
    ));
    assert!(draft("pau", "pa").is_ok());
    // Whatever anna writes comes after her refused operation.
    assert!(matches!(
        draft(ANNA, "pa"),
        Err(StoreError::Rejected(Rejection::AfterOwnPreviousOp(
            OwnPreviousOp::Refused
        )))
    ));
}

#[test]
fn a_new_look_changes_nothing_about_the_data() {
    let store = store(first());
    release(&store, "v1", 0, &first());
    release(&store, "v2", 1, &restyled());
    let topic = items(&store);
    // This device still has the first look: what the new one writes names
    // the same rules, and is read.
    assert_eq!(rules(&restyled()), rules(&first()));
    store
        .receive(&topic, &add_item("a1", 0, "pa", rules(&restyled())))
        .unwrap();
    assert_eq!(hashes(&store, &topic), op_hashes(&["a1"]));
    let versions = store.versions.published().unwrap();
    assert_eq!(versions[0].rules, versions[1].rules);
}

#[test]
fn what_newer_rules_made_waits_for_the_bundle_that_carries_them() {
    let database_file = tempfile::tempdir().unwrap();
    let path = database_file.path().join("data.db");
    let topic = {
        let store = ToolStore::new(first(), Database::open(&path).unwrap()).unwrap();
        release(&store, "v1", 0, &first());
        release(&store, "v2", 1, &stricter());
        let topic = items(&store);
        store
            .receive(&topic, &add_item("a1", 0, "pa", rules(&first())))
            .unwrap();
        // Written under rules this device's bundle does not carry.
        store
            .receive(&topic, &add_item("a2", 1, "ous", rules(&stricter())))
            .unwrap();
        assert_eq!(hashes(&store, &topic), op_hashes(&["a1"]));
        // It keeps writing under its own rules.
        store
            .draft(
                &topic,
                &author("pau"),
                "add-item",
                json!({ "text": "un text llarg" }),
                Vec::new(),
            )
            .unwrap();
        topic
    };
    // The device moves to the new version's bundle: what waited is
    // validated.
    let store = ToolStore::new(stricter(), Database::open(&path).unwrap()).unwrap();
    assert_eq!(hashes(&store, &topic), op_hashes(&["a1", "a2"]));
}

#[test]
fn nothing_builds_on_what_later_rules_made() {
    let store = store(stricter());
    release(&store, "v1", 0, &first());
    release(&store, "v2", 1, &stricter());
    let topic = items(&store);
    let (old, new) = (rules(&first()), rules(&stricter()));
    store
        .receive(&topic, &add_item("a1", 0, "pa", new))
        .unwrap();
    // Under the first rules, naming something the later ones accepted: it
    // is refused, as rules never read what later rules made.
    let mut names_later = add_item("b1", 0, "ous", old);
    names_later.op.written.author = author("bernat");
    names_later.op.written.op_type = "remove-item".to_string();
    names_later.op.written.payload = json!({ "item": op_hash("a1") });
    store.receive(&topic, &names_later).unwrap();
    assert_eq!(hashes(&store, &topic), op_hashes(&["a1"]));
    // Under the later rules, the same is accepted.
    let mut names_same = names_later.clone();
    names_same.op.hash = op_hash("d1");
    names_same.op.written.author = author("dolors");
    names_same.op.written.rules = new;
    store.receive(&topic, &names_same).unwrap();
    assert_eq!(hashes(&store, &topic), op_hashes(&["a1", "d1"]));
    // Nor does its own author go back to the first rules after it.
    store
        .receive(&topic, &add_item("a2", 1, "ous", old))
        .unwrap();
    assert_eq!(hashes(&store, &topic), op_hashes(&["a1", "d1"]));
    // Side by side with it is fine: someone still on the old version.
    let mut beside = add_item("c1", 0, "un text ben llarg", old);
    beside.op.written.author = author("carme");
    store.receive(&topic, &beside).unwrap();
    assert_eq!(hashes(&store, &topic), op_hashes(&["a1", "c1", "d1"]));
}

#[test]
fn rules_that_were_replaced_do_not_come_back() {
    let store = store(stricter());
    release(&store, "v1", 0, &first());
    release(&store, "v2", 1, &stricter());

    // The first rules again, as they were: each set of rules has one place
    // in the tool's past, which is how an operation's rules say when it was
    // written. Not even a bundle can be made of it.
    let came_back = ToolBundle::new(list_files(ANY_TEXT, "<h1>Hola</h1>"))
        .unwrap()
        .as_version_after(&stricter())
        .compile();
    assert!(came_back.is_err());
    let again = VersionOp::Version {
        name: "Compra".to_string(),
        bundle: edited_bundle(),
        rules: first().rules_hash(),
        accepts: None,
    };
    store
        .receive_version(&in_versions("v3", AUTHOR, 2, again.clone()))
        .unwrap();
    assert_eq!(store.versions.published().unwrap().len(), 2);

    // The author's own device does not publish it either.
    let fresh = self::store(stricter());
    release(&fresh, "v1", 0, &first());
    release(&fresh, "v2", 1, &stricter());
    assert!(matches!(
        fresh.versions.validate_draft(&author(AUTHOR), &again),
        Err(StoreError::Rejected(Rejection::Version(_)))
    ));
    // The rules it has now, with another look, are no change of rules.
    let restyled = VersionOp::Version {
        name: "Compra".to_string(),
        bundle: edited_bundle(),
        rules: stricter().rules_hash(),
        accepts: None,
    };
    assert!(
        fresh
            .versions
            .validate_draft(&author(AUTHOR), &restyled)
            .is_ok()
    );
    release(&fresh, "v3", 2, &stricter());
    let published = fresh.versions.published().unwrap();
    assert_eq!(published.len(), 3);
    assert_eq!(published[1].rules, published[2].rules);
}

/// The change `by` asks for, made on the version called `based_on`.
fn change_request(hash: &str, by: &str, seq: u64, based_on: &str) -> ReceivedVersionOp {
    let request = VersionOp::ChangeRequest {
        name: "Compra".to_string(),
        bundle: edited_bundle(),
        rules: first().rules_hash(),
        based_on: op_hash(based_on),
    };
    ReceivedVersionOp {
        timestamp: 100 + seq,
        ..in_versions(hash, by, seq, request)
    }
}

#[test]
fn anyone_but_the_author_asks_for_changes() {
    let store = store(first());
    release(&store, "v1", 0, &first());
    let receive = |op: &ReceivedVersionOp| store.receive_version(op).unwrap();
    let open = || -> Vec<OpHash> {
        let requests = store.versions.change_requests().unwrap();
        requests
            .into_iter()
            .filter(|request| request.state == RequestState::Waiting)
            .map(|request| request.hash)
            .collect()
    };

    receive(&change_request("r1", ANNA, 0, "v1"));
    let requests = store.versions.change_requests().unwrap();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].author, author(ANNA));
    assert_eq!(requests[0].based_on, op_hash("v1"));

    // Not made on a version.
    receive(&change_request("x1", "bernat", 0, "r1"));
    assert_eq!(open(), op_hashes(&["r1"]));

    // Asking is not publishing: the tool's versions are still the author's.
    assert_eq!(store.versions.published().unwrap().len(), 1);

    // A version that takes a request in closes it.
    receive(&accepting("v2", 1, &restyled(), "r1"));
    let published = store.versions.published().unwrap();
    assert_eq!(published.len(), 2);
    assert_eq!(published[1].accepts, Some(op_hash("r1")));
    assert!(open().is_empty());

    // Before anything is signed, too.
    let on = |based_on: &str| VersionOp::ChangeRequest {
        name: "Compra".to_string(),
        bundle: edited_bundle(),
        rules: first().rules_hash(),
        based_on: op_hash(based_on),
    };
    let ferran = author("ferran");
    store.versions.validate_draft(&ferran, &on("v2")).unwrap();
    assert!(matches!(
        store.versions.validate_draft(&ferran, &on("r1")),
        Err(StoreError::Rejected(Rejection::Version(_)))
    ));
}

#[test]
fn what_arrives_before_what_it_builds_on_is_held_until_that_is_valid() {
    let store = store(first());
    let receive = |op: &ReceivedVersionOp| store.receive_version(op).unwrap();
    let mut events = store.events();

    // Made on a version that has not arrived, and answered before it has.
    receive(&change_request("r1", ANNA, 0, "v1"));
    receive(&accepting("v2", 1, &restyled(), "r1"));
    assert!(store.versions.published().unwrap().is_empty());
    assert!(store.versions.change_requests().unwrap().is_empty());
    let nothing_became_valid = std::iter::from_fn(|| events.try_recv().ok())
        .all(|event| event == StoreEvent::OperationTakenIn);
    assert!(nothing_became_valid);

    release(&store, "v1", 0, &first());
    let published: Vec<OpHash> = store
        .versions
        .published()
        .unwrap()
        .into_iter()
        .map(|version| version.hash)
        .collect();
    assert_eq!(published, [op_hash("v1"), op_hash("v2")]);
    let requests = store.versions.change_requests().unwrap();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].state, RequestState::Accepted);
    // Each is told after what it builds on.
    let told: Vec<&str> = std::iter::from_fn(|| events.try_recv().ok())
        .filter_map(|event| match event {
            StoreEvent::VersionPublished(version) if version.accepts.is_none() => Some("v1"),
            StoreEvent::VersionPublished(_) => Some("v2"),
            StoreEvent::ChangeRequested(_) => Some("r1"),
            StoreEvent::ChangeRequestDeclined { .. } => Some("declined"),
            StoreEvent::OperationTakenIn | StoreEvent::LogGrew(_) => None,
        })
        .collect();
    assert_eq!(told, ["v1", "r1", "v2"]);

    // Whatever builds on a refused one is refused when it arrives or after.
    receive(&change_request("r2", "bernat", 1, "v2"));
    receive(&in_versions(
        "x0",
        "bernat",
        0,
        VersionOp::Decline {
            declines: op_hash("r1"),
        },
    ));
    assert_eq!(store.versions.change_requests().unwrap().len(), 1);
}

#[test]
fn the_author_publishes_versions_and_does_not_ask() {
    let store = store(first());
    release(&store, "v1", 0, &first());
    store
        .receive_version(&change_request("r1", ANNA, 0, "v1"))
        .unwrap();

    // A version can only accept a change request.
    let accepts = |request: &str| accepting("v2", 1, &restyled(), request);
    let the_author = author(AUTHOR);
    assert!(matches!(
        store
            .versions
            .validate_draft(&the_author, &accepts("v1").op),
        Err(StoreError::Rejected(Rejection::Version(_)))
    ));
    store
        .versions
        .validate_draft(&the_author, &accepts("r1").op)
        .unwrap();

    // The author's own request is refused, and so is a version of theirs
    // that accepts what is not a request.
    let own = change_request("r2", AUTHOR, 1, "v1").op;
    assert!(matches!(
        store.versions.validate_draft(&the_author, &own),
        Err(StoreError::Rejected(Rejection::Version(_)))
    ));
    store.receive_version(&accepts("v1")).unwrap();
    assert_eq!(store.versions.published().unwrap().len(), 1);
    assert_eq!(store.versions.change_requests().unwrap().len(), 1);
}

fn decline(hash: &str, by: &str, seq: u64, declines: &str) -> ReceivedVersionOp {
    let decline = VersionOp::Decline {
        declines: op_hash(declines),
    };
    in_versions(hash, by, seq, decline)
}

#[test]
fn the_author_answers_each_request_once() {
    let store = store(first());
    release(&store, "v1", 0, &first());
    let receive = |op: &ReceivedVersionOp| store.receive_version(op).unwrap();
    receive(&change_request("r1", ANNA, 0, "v1"));
    receive(&change_request("r2", "bernat", 0, "v1"));
    let state = |hash: &str| {
        let requests = store.versions.change_requests().unwrap();
        requests
            .into_iter()
            .find(|request| request.hash == op_hash(hash))
            .unwrap()
            .state
    };
    let the_author = author(AUTHOR);
    let declining = |request: &str| decline("d", AUTHOR, 1, request).op;

    // Only the author declines, and only a request.
    receive(&decline("d0", ANNA, 1, "r1"));
    assert!(matches!(
        store.versions.validate_draft(&the_author, &declining("v1")),
        Err(StoreError::Rejected(Rejection::Version(_)))
    ));
    assert_eq!(state("r1"), RequestState::Waiting);

    receive(&decline("d1", AUTHOR, 1, "r1"));
    assert_eq!(state("r1"), RequestState::Declined);
    assert_eq!(state("r2"), RequestState::Waiting);

    // A declined request can't be accepted, nor declined again.
    receive(&accepting("v2", 2, &restyled(), "r1"));
    assert_eq!(store.versions.published().unwrap().len(), 1);
    assert!(matches!(
        store.versions.validate_draft(&the_author, &declining("r1")),
        Err(StoreError::Rejected(Rejection::Version(_)))
    ));

    // An accepted one can't be declined.
    let store = self::store(first());
    release(&store, "v1", 0, &first());
    let receive = |op: &ReceivedVersionOp| store.receive_version(op).unwrap();
    receive(&change_request("r1", ANNA, 0, "v1"));
    receive(&accepting("v2", 1, &restyled(), "r1"));
    receive(&decline("d1", AUTHOR, 2, "r1"));
    let requests = store.versions.change_requests().unwrap();
    assert_eq!(requests[0].state, RequestState::Accepted);
    assert_eq!(store.versions.published().unwrap().len(), 2);
}

#[test]
fn a_topic_type_the_rules_dropped_can_not_be_opened() {
    let dir = tempfile::tempdir().unwrap();
    let database = || Database::open(&dir.path().join("data.db")).unwrap();
    let store = ToolStore::new(first(), database()).unwrap();
    release(&store, "v1", 0, &first());
    items(&store);
    drop(store);

    let mut renamed = list_files(ANY_TEXT, "<h1>Hola</h1>");
    for path in list_files(ANY_TEXT, "").keys() {
        if let Some(rest) = path.strip_prefix(rules!("items/")) {
            let contents = renamed.remove(path).unwrap();
            renamed.insert(format!("rules/topics/things/{rest}"), contents);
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
        reopened.topics.topic("items", ""),
        Err(StoreError::UnknownTopicType(_))
    ));
    assert!(reopened.topics.subscribed().unwrap().is_empty());
}

#[test]
fn a_device_wants_the_newest_bundle_and_the_requests_that_are_its_business() {
    let store = store(first());
    let wanted = |me: &str| -> Vec<(BundleHash, Author)> {
        let wanted = store.versions.bundles_wanted(&author(me)).unwrap();
        wanted
            .into_iter()
            .map(|wanted| (wanted.bundle, wanted.author))
            .collect()
    };
    let bundle_of = |tool: &Tool| (tool.bundle().hash(), author(AUTHOR));
    // Nothing until a version arrives.
    assert!(wanted(ANNA).is_empty());

    release(&store, "v1", 0, &first());
    assert_eq!(wanted(ANNA), [bundle_of(&first())]);

    // A newer version's bundle takes the place of the one before it.
    release(&store, "v2", 1, &restyled());
    assert_eq!(wanted(ANNA), [bundle_of(&restyled())]);

    // A change request's bundle only reaches the tool's author and whoever
    // asked.
    store
        .receive_version(&change_request("r1", ANNA, 0, "v2"))
        .unwrap();
    let requested = (edited_bundle(), author(ANNA));
    assert_eq!(wanted(ANNA), [bundle_of(&restyled()), requested]);
    assert_eq!(wanted(AUTHOR), [bundle_of(&restyled()), requested]);
    assert_eq!(wanted("bernat"), [bundle_of(&restyled())]);
}

#[test]
fn every_operation_taken_in_is_told_valid_yet_or_not() {
    let store = store(first());
    let mut events = store.events();
    let mut taken_in = || {
        std::iter::from_fn(|| events.try_recv().ok())
            .filter(|event| *event == StoreEvent::OperationTakenIn)
            .count()
    };
    let topic = items(&store);
    // Waits for a version with its rules.
    let waiting = add_item("a1", 0, "pa", rules(&first()));
    store.receive(&topic, &waiting).unwrap();
    assert!(hashes(&store, &topic).is_empty());
    assert_eq!(taken_in(), 1);

    release(&store, "v1", 0, &first());
    assert_eq!(hashes(&store, &topic), op_hashes(&["a1"]));
    assert_eq!(taken_in(), 1);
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
