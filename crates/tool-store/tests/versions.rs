//! A tool's versions: only its author publishes them, they begin with the
//! rules the tool's genesis names, every operation is validated by the rules
//! it names once a version has them, and nothing builds on what was written
//! after a later change of the rules. Anyone else asks for changes there,
//! which are accepted once the author's branch has them.

mod fixtures;

use std::sync::Arc;

use fixtures::{shuffled, whole_logs};
use serde_json::json;
use tool::{
    Author, BundleHash, GenesisNonce, Op, OpHash, RulesHash, Tool, TopicId, WrittenOp,
    testing::TestTool,
};
use tool_store::{
    Carried, Database, OwnPreviousOp, ReceivedOp, ReceivedVersionOp, Rejection, RequestState,
    StoreError, StoreEvent, ToolStore, Version, VersionOp, VersionRejection,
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

fn list(validate: &str, title: &str) -> TestTool {
    TestTool::new()
        .ui("index.html", title)
        .public_topic("items")
        .op("items", "add-item", r#"{ "type": "object", "required": ["text"] }"#, validate)
        .op(
            "items",
            "remove-item",
            r#"{ "type": "object", "required": ["item"] }"#,
            "export function validate(op, ctx) { return ctx.get(op.payload.item).type === 'add-item'; }",
        )
}

const ANY_TEXT: &str = "export function validate(op) { return op.payload.text.length > 0; }";
const SHORT_TEXT: &str = "export function validate(op) { return op.payload.text.length > 0 && op.payload.text.length < 5; }";

/// The list as its author first made it: any text goes.
fn first() -> Arc<Tool> {
    Arc::new(
        list(ANY_TEXT, "<h1>Hola</h1>")
            .bundle()
            .made_by(author(AUTHOR), GenesisNonce::from([0; 16]))
            .compile()
            .unwrap(),
    )
}

fn after(previous: &Tool, validate: &str, title: &str) -> Arc<Tool> {
    Arc::new(
        list(validate, title)
            .bundle()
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

/// The version `tool` makes of these others.
fn made_from(tool: &Tool, parents: &[&Version]) -> Version {
    Version {
        bundle: tool.bundle().hash(),
        rules: tool.rules_hash(),
        parents: parents.iter().map(|parent| parent.hash()).collect(),
    }
}

/// What a tool begins with.
fn beginning() -> Version {
    made_from(&first(), &[])
}

/// An edit nobody has the files of, made from these versions; `edit` tells
/// one from another.
fn edited(edit: &str, parents: &[&Version]) -> Version {
    Version {
        bundle: BundleHash::of(edit.as_bytes()),
        ..made_from(&first(), parents)
    }
}

/// The author publishes the version `before` leads to.
fn publishing(hash: &str, seq: u64, before: &[&Version], version: &Version) -> ReceivedVersionOp {
    let carried = Carried::new(before.iter().copied().cloned().collect(), version.clone());
    in_versions(hash, AUTHOR, seq, VersionOp::Version(carried))
}

/// `by` asks for the version `before` leads to.
fn asking(
    hash: &str,
    by: &str,
    seq: u64,
    before: &[&Version],
    version: &Version,
) -> ReceivedVersionOp {
    let carried = Carried::new(before.iter().copied().cloned().collect(), version.clone());
    ReceivedVersionOp {
        timestamp: 100 + seq,
        ..in_versions(hash, by, seq, VersionOp::ChangeRequest(carried))
    }
}

/// Publishes `tool` as the author's version number `seq`, called `hash`,
/// made from the newest one the store has.
fn release(store: &ToolStore, hash: &str, seq: u64, tool: &Tool) -> Version {
    let published = store.versions.published().unwrap();
    let version = made_from(tool, &published.last().into_iter().collect::<Vec<_>>());
    store
        .receive_version(&publishing(hash, seq, &[], &version))
        .unwrap();
    version
}

/// Why the store would refuse to publish this.
fn refusal(store: &ToolStore, by: &str, op: &ReceivedVersionOp) -> Option<VersionRejection> {
    match store.versions.validate_draft(&author(by), &op.op) {
        Ok(()) => None,
        Err(StoreError::Rejected(Rejection::Version(rejection))) => Some(rejection),
        Err(error) => panic!("{error}"),
    }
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
    let version = publishing("x1", 0, &[], &beginning());
    let by_anna = ReceivedVersionOp {
        author: author(ANNA),
        ..version.clone()
    };
    store.receive_version(&by_anna).unwrap();
    assert!(store.versions.published().unwrap().is_empty());
    assert!(!store.versions.can_write().unwrap());

    // Nobody but the author can even prepare one.
    let fresh = self::store(first());
    assert_eq!(
        refusal(&fresh, ANNA, &version),
        Some(VersionRejection::NotTheAuthor)
    );
    assert_eq!(refusal(&fresh, AUTHOR, &version), None);
}

#[test]
fn a_tools_versions_begin_with_the_rules_its_genesis_names() {
    // Not even the author begins the tool another way in its network: a
    // first version with other rules is refused, and so is whatever comes
    // after it.
    let other_rules = made_from(&stricter(), &[]);
    let hijacked = store(first());
    hijacked
        .receive_version(&publishing("x0", 0, &[], &other_rules))
        .unwrap();
    let after_it = made_from(&first(), &[&other_rules]);
    hijacked
        .receive_version(&publishing("x1", 1, &[], &after_it))
        .unwrap();
    assert!(hijacked.versions.published().unwrap().is_empty());
    assert!(!hijacked.versions.can_write().unwrap());

    // A later version waits for the first one, then stands.
    let store = self::store(first());
    let (one, two) = (beginning(), made_from(&stricter(), &[&beginning()]));
    store
        .receive_version(&publishing("v2", 1, &[], &two))
        .unwrap();
    assert!(store.versions.published().unwrap().is_empty());
    store
        .receive_version(&publishing("v1", 0, &[], &one))
        .unwrap();
    assert_eq!(store.versions.published().unwrap(), [one, two.clone()]);

    // A device that runs a later version asks the same of the first one:
    // every version's bundle carries the genesis as it was written.
    assert_eq!(stricter().genesis(), first().genesis());
    let later = self::store(stricter());
    later
        .receive_version(&publishing("x0", 0, &[], &other_rules))
        .unwrap();
    assert!(later.versions.published().unwrap().is_empty());

    // The author's own device does not begin it another way either, nor
    // from something that came before.
    let fresh = self::store(first());
    let refused = |version: &Version, before: &[&Version]| {
        refusal(&fresh, AUTHOR, &publishing("v1", 0, before, version))
    };
    assert_eq!(
        refused(&other_rules, &[]),
        Some(VersionRejection::NotTheGenesisRules)
    );
    let made_from_another = edited("b", &[&beginning()]);
    let not_a_beginning = Some(VersionRejection::NotABeginning);
    assert_eq!(refused(&made_from_another, &[]), not_a_beginning);
    assert_eq!(
        refused(&made_from_another, &[&beginning()]),
        not_a_beginning
    );
    assert_eq!(refused(&beginning(), &[]), None);
}

#[test]
fn main_never_leaves_a_version_behind() {
    let store = store(first());
    let one = release(&store, "v1", 0, &first());
    let two = release(&store, "v2", 1, &restyled());
    let refused = |before: &[&Version], version: &Version| {
        refusal(&store, AUTHOR, &publishing("v3", 2, before, version))
    };

    let from_the_newest = edited("a", &[&two]);
    assert_eq!(refused(&[], &from_the_newest), None);
    let leaves = Some(VersionRejection::LeavesMain);
    assert_eq!(refused(&[], &edited("a", &[&one])), leaves);
    // The same version again is no version after it.
    assert_eq!(refused(&[], &two), leaves);
    // Nor does it begin again.
    let begins_again = edited("a", &[]);
    assert_eq!(
        refused(&[&begins_again], &edited("b", &[&two, &begins_again])),
        Some(VersionRejection::NotABeginning)
    );

    // All it comes from is in what it carries or in the author's log
    // already, and it carries nothing else.
    let elsewhere = edited("elsewhere", &[&one]);
    let with_it = edited("b", &[&two, &elsewhere]);
    assert_eq!(refused(&[], &with_it), Some(VersionRejection::NotFromMain));
    assert_eq!(refused(&[&elsewhere], &with_it), None);
    assert_eq!(
        refused(&[&elsewhere], &from_the_newest),
        Some(VersionRejection::CarriesOthers)
    );

    // One that arrives so is refused, and all that comes after it.
    store
        .receive_version(&publishing("x3", 2, &[], &edited("a", &[&one])))
        .unwrap();
    store
        .receive_version(&publishing("x4", 3, &[], &from_the_newest))
        .unwrap();
    assert_eq!(store.versions.published().unwrap(), [one, two]);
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
    let came_back = list(ANY_TEXT, "<h1>Hola</h1>")
        .bundle()
        .as_version_after(&stricter())
        .compile();
    assert!(came_back.is_err());
    let again = |store: &ToolStore| {
        let newest = store.versions.published().unwrap().pop().unwrap();
        publishing("v3", 2, &[], &edited("again", &[&newest]))
    };
    store.receive_version(&again(&store)).unwrap();
    assert_eq!(store.versions.published().unwrap().len(), 2);

    // The author's own device does not publish it either.
    let fresh = self::store(stricter());
    release(&fresh, "v1", 0, &first());
    release(&fresh, "v2", 1, &stricter());
    assert_eq!(
        refusal(&fresh, AUTHOR, &again(&fresh)),
        Some(VersionRejection::RulesCameBack)
    );
    // The rules it has now, with another look, are no change of rules.
    release(&fresh, "v3", 2, &stricter());
    let published = fresh.versions.published().unwrap();
    assert_eq!(published.len(), 3);
    assert_eq!(published[1].rules, published[2].rules);
}

/// The hashes of the change requests in this state.
fn requests_that_are(store: &ToolStore, state: RequestState) -> Vec<OpHash> {
    let requests = store.versions.change_requests().unwrap();
    requests
        .into_iter()
        .filter(|request| request.state == state)
        .map(|request| request.hash)
        .collect()
}

#[test]
fn anyone_but_the_author_asks_for_changes() {
    let store = store(first());
    let one = release(&store, "v1", 0, &first());
    let receive = |op: &ReceivedVersionOp| store.receive_version(op).unwrap();
    let waiting = || requests_that_are(&store, RequestState::Waiting);

    let annas = edited("anna's", &[&one]);
    receive(&asking("r1", ANNA, 0, &[], &annas));
    let requests = store.versions.change_requests().unwrap();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].author, author(ANNA));
    assert_eq!(requests[0].version(), &annas);
    assert_eq!(requests[0].base, one);

    // Asking is not publishing: the tool's versions are still the author's.
    assert_eq!(
        store.versions.published().unwrap(),
        std::slice::from_ref(&one)
    );

    // Nor is it a version of the tool, for others to ask on: whoever does
    // says all it takes to get there.
    let bernats = edited("bernat's", &[&annas]);
    receive(&asking("x1", "bernat", 0, &[], &bernats));
    assert_eq!(waiting(), op_hashes(&["r1"]));
    receive(&asking("r2", "carme", 0, &[&annas], &bernats));
    assert_eq!(waiting().len(), 2);
    assert_eq!(store.versions.change_requests().unwrap()[1].base, one);

    // Before anything is signed, too.
    let refused = |before: &[&Version], version: &Version| {
        refusal(&store, "ferran", &asking("r", "ferran", 0, before, version))
    };
    assert_eq!(refused(&[], &annas), None);
    assert_eq!(refused(&[], &bernats), Some(VersionRejection::NotFromMain));
    assert_eq!(
        refused(&[], &edited("begins", &[])),
        Some(VersionRejection::NotABeginning)
    );
}

#[test]
fn a_request_is_accepted_once_main_has_its_version() {
    let accepted = |store: &ToolStore| requests_that_are(store, RequestState::Accepted);

    // As it was asked, with nothing published since: it is the newest one.
    let store = self::store(first());
    let one = release(&store, "v1", 0, &first());
    let draft = edited("a draft", &[&one]);
    let annas = edited("anna's", &[&draft]);
    let asked = asking("r1", ANNA, 0, &[&draft], &annas);
    store.receive_version(&asked).unwrap();
    assert!(accepted(&store).is_empty());
    let as_asked = publishing("v2", 1, &[&draft], &annas);
    store.receive_version(&as_asked).unwrap();
    assert_eq!(accepted(&store), op_hashes(&["r1"]));
    let published = store.versions.published().unwrap();
    assert_eq!(published, [one.clone(), annas.clone()]);
    // What it changed is still told from where it began.
    assert_eq!(store.versions.change_requests().unwrap()[0].base, one);

    // Another device has the whole of `main` without the request, and tells
    // the same if it arrives later.
    let late = self::store(first());
    release(&late, "v1", 0, &first());
    late.receive_version(&as_asked).unwrap();
    assert_eq!(late.versions.published().unwrap(), published);
    late.receive_version(&asked).unwrap();
    assert_eq!(
        late.versions.change_requests().unwrap(),
        store.versions.change_requests().unwrap()
    );

    // With others published since, in a version made from both.
    let store = self::store(first());
    let one = release(&store, "v1", 0, &first());
    store.receive_version(&asked).unwrap();
    let two = release(&store, "v2", 1, &restyled());
    assert_eq!(store.versions.change_requests().unwrap()[0].base, one);
    let both = edited("both", &[&two, &annas]);
    let taking_in = publishing("v3", 2, &[&draft, &annas], &both);
    store.receive_version(&taking_in).unwrap();
    assert_eq!(accepted(&store), op_hashes(&["r1"]));
    assert_eq!(store.versions.published().unwrap().last(), Some(&both));

    // What Anna made meanwhile goes on from what was taken in.
    let later = edited("anna's later", &[&annas]);
    store
        .receive_version(&asking("r2", ANNA, 1, &[], &later))
        .unwrap();
    let requests = store.versions.change_requests().unwrap();
    assert_eq!(requests[1].state, RequestState::Waiting);
    assert_eq!(requests[1].base, annas);
}

#[test]
fn a_request_waits_for_the_version_it_was_made_from() {
    let store = store(first());
    let receive = |op: &ReceivedVersionOp| store.receive_version(op).unwrap();
    let mut events = store.events();
    let one = beginning();
    let two = made_from(&restyled(), &[&one]);
    let annas = edited("anna's", &[&two]);

    receive(&asking("r1", ANNA, 0, &[], &annas));
    receive(&publishing("v2", 1, &[], &two));
    assert!(store.versions.published().unwrap().is_empty());
    assert!(store.versions.change_requests().unwrap().is_empty());
    let nothing_became_valid = std::iter::from_fn(|| events.try_recv().ok())
        .all(|event| event == StoreEvent::OperationTakenIn);
    assert!(nothing_became_valid);

    release(&store, "v1", 0, &first());
    assert_eq!(
        store.versions.published().unwrap(),
        [one.clone(), two.clone()]
    );
    // Each is told after what it comes from.
    let told: Vec<Version> = std::iter::from_fn(|| events.try_recv().ok())
        .filter_map(|event| match event {
            StoreEvent::VersionPublished(version) => Some(version),
            StoreEvent::ChangeRequested(request) => Some(request.version().clone()),
            _ => None,
        })
        .collect();
    assert_eq!(told, [one, two.clone(), annas]);

    // Whatever builds on a refused one is refused when it arrives or after.
    receive(&asking(
        "r2",
        "bernat",
        1,
        &[],
        &edited("bernat's", &[&two]),
    ));
    receive(&decline("x0", "bernat", 0, "r1"));
    assert_eq!(store.versions.change_requests().unwrap().len(), 1);
}

#[test]
fn the_order_versions_arrive_in_changes_nothing() {
    let one = beginning();
    let two = made_from(&restyled(), &[&one]);
    let draft = edited("a draft", &[&one]);
    let annas = edited("anna's", &[&draft]);
    let both = edited("both", &[&two, &annas]);
    let later = edited("anna's later", &[&annas]);
    let bernats = edited("bernat's", &[&both]);
    let nowhere = edited("nowhere", &[&edited("unknown", &[&one])]);
    let arrivals = [
        publishing("v1", 0, &[], &one),
        publishing("v2", 1, &[], &two),
        asking("r1", ANNA, 0, &[&draft], &annas),
        publishing("v3", 2, &[&draft, &annas], &both),
        asking("r2", ANNA, 1, &[], &later),
        asking("r3", "bernat", 0, &[], &bernats),
        decline("d1", AUTHOR, 3, "r3"),
        asking("x1", "carme", 0, &[], &nowhere),
        asking("x2", "dolors", 0, &[&draft], &bernats),
    ];
    let after = |order: &[usize]| {
        let store = store(first());
        for &index in order {
            store.receive_version(&arrivals[index]).unwrap();
        }
        (
            store.versions.published().unwrap(),
            store.versions.change_requests().unwrap(),
        )
    };
    let in_order = after(&(0..arrivals.len()).collect::<Vec<_>>());
    assert_eq!(in_order.0, [one.clone(), two, both.clone()]);
    let asked: Vec<_> = in_order
        .1
        .iter()
        .map(|request| (request.hash, request.state, request.base.clone()))
        .collect();
    let expected = [
        (op_hash("r1"), RequestState::Accepted, one),
        (op_hash("r3"), RequestState::Declined, both),
        (op_hash("r2"), RequestState::Waiting, annas),
    ];
    assert_eq!(asked.len(), expected.len());
    assert!(expected.iter().all(|one| asked.contains(one)));
    for seed in 0..200 {
        let order = shuffled(arrivals.len(), seed);
        assert_eq!(after(&order), in_order, "{order:?}");
    }
}

#[test]
fn the_author_publishes_versions_and_does_not_ask() {
    let store = store(first());
    let one = release(&store, "v1", 0, &first());
    let own = asking("r1", AUTHOR, 1, &[], &edited("own", &[&one]));
    assert_eq!(
        refusal(&store, AUTHOR, &own),
        Some(VersionRejection::AuthorAsks)
    );
    store.receive_version(&own).unwrap();
    assert!(store.versions.change_requests().unwrap().is_empty());
}

fn decline(hash: &str, by: &str, seq: u64, declines: &str) -> ReceivedVersionOp {
    let decline = VersionOp::Decline {
        declines: op_hash(declines),
    };
    in_versions(hash, by, seq, decline)
}

#[test]
fn the_author_declines_a_request_that_waits() {
    let store = store(first());
    let one = release(&store, "v1", 0, &first());
    let receive = |op: &ReceivedVersionOp| store.receive_version(op).unwrap();
    let annas = edited("anna's", &[&one]);
    receive(&asking("r1", ANNA, 0, &[], &annas));
    receive(&asking(
        "r2",
        "bernat",
        0,
        &[],
        &edited("bernat's", &[&one]),
    ));
    let answers_nothing = Some(VersionRejection::AnswersNothing);
    let declining = |request: &str| {
        let decline = decline("d", AUTHOR, 1, request);
        refusal(&store, AUTHOR, &decline)
    };

    // Only the author declines, and only a request.
    receive(&decline("d0", ANNA, 1, "r1"));
    assert_eq!(declining("v1"), answers_nothing);
    assert_eq!(requests_that_are(&store, RequestState::Waiting).len(), 2);

    receive(&decline("d1", AUTHOR, 1, "r1"));
    assert_eq!(
        requests_that_are(&store, RequestState::Declined),
        op_hashes(&["r1"])
    );
    assert_eq!(
        requests_that_are(&store, RequestState::Waiting),
        op_hashes(&["r2"])
    );
    assert_eq!(declining("r1"), answers_nothing);

    // Once `main` has it, it was accepted, whatever was said before, and
    // is no longer there to decline.
    receive(&publishing("v2", 2, &[], &annas));
    assert_eq!(
        requests_that_are(&store, RequestState::Accepted),
        op_hashes(&["r1"])
    );
    assert_eq!(declining("r1"), answers_nothing);
}

#[test]
fn a_topic_type_the_rules_dropped_can_not_be_opened() {
    let dir = tempfile::tempdir().unwrap();
    let database = || Database::open(&dir.path().join("data.db")).unwrap();
    let store = ToolStore::new(first(), database()).unwrap();
    release(&store, "v1", 0, &first());
    items(&store);
    drop(store);

    let things = Arc::new(
        TestTool::new()
            .public_topic("things")
            .bundle()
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
    // asked, and those of the versions before it reach nobody.
    let newest = store.versions.published().unwrap().pop().unwrap();
    let draft = edited("a draft", &[&newest]);
    let asked = edited("anna's", &[&draft]);
    store
        .receive_version(&asking("r1", ANNA, 0, &[&draft], &asked))
        .unwrap();
    let requested = (asked.bundle, author(ANNA));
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
