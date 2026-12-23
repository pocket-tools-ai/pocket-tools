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
    Branch, Database, OwnPreviousOp, ReceivedOp, ReceivedVersionOp, Rejection, RequestState,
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

/// `by` publishes this version: nothing by itself, until something names it.
fn makes(by: &str, seq: u64, version: &Version) -> ReceivedVersionOp {
    let op = VersionOp::Version(version.clone());
    in_versions(&format!("{by}-{seq}"), by, seq, op)
}

/// The author moves `main` to this version.
fn moves_main(seq: u64, version: &Version) -> ReceivedVersionOp {
    let head = VersionOp::SetBranchHead {
        branch: Branch::Main,
        version: version.hash(),
    };
    in_versions(&format!("{AUTHOR}-{seq}"), AUTHOR, seq, head)
}

/// `by` asks `main` to take this version in.
fn asks(hash: &str, by: &str, seq: u64, version: &Version) -> ReceivedVersionOp {
    let version = version.hash();
    ReceivedVersionOp {
        timestamp: 100 + seq,
        ..in_versions(hash, by, seq, VersionOp::ChangeRequest { version })
    }
}

fn receive(store: &ToolStore, ops: impl IntoIterator<Item = ReceivedVersionOp>) {
    for op in ops {
        store.receive_version(&op).unwrap();
    }
}

/// Publishes `tool` as the author's version number `nth`, made from the
/// newest one the store has: two operations in the author's log.
fn release(store: &ToolStore, nth: u64, tool: &Tool) -> Version {
    let published = store.versions.published().unwrap();
    let version = made_from(tool, &published.last().into_iter().collect::<Vec<_>>());
    let ops = [
        makes(AUTHOR, 2 * nth, &version),
        moves_main(2 * nth + 1, &version),
    ];
    receive(store, ops);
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
    let one = release(&store, 0, &first());
    // Anyone makes one, which is nothing by itself.
    let annas = edited("anna's", &[&one]);
    receive(&store, [makes(ANNA, 0, &annas)]);
    let by_anna = ReceivedVersionOp {
        author: author(ANNA),
        ..moves_main(1, &annas)
    };
    assert_eq!(
        refusal(&store, ANNA, &by_anna),
        Some(VersionRejection::NotTheAuthor)
    );
    receive(&store, [by_anna]);
    assert_eq!(store.versions.published().unwrap(), [one]);

    // Nobody else begins the tool.
    let fresh = self::store(first());
    let begins = makes(AUTHOR, 0, &beginning());
    assert_eq!(
        refusal(&fresh, ANNA, &begins),
        Some(VersionRejection::NotABeginning)
    );
    assert_eq!(refusal(&fresh, AUTHOR, &begins), None);
}

#[test]
fn a_tools_versions_begin_with_the_rules_its_genesis_names() {
    // Not even the author begins the tool another way in its network: a
    // first version with other rules is refused, and so is whatever comes
    // after it.
    let other_rules = made_from(&stricter(), &[]);
    let hijacked = store(first());
    receive(
        &hijacked,
        [
            makes(AUTHOR, 0, &other_rules),
            moves_main(1, &other_rules),
            makes(AUTHOR, 2, &beginning()),
            moves_main(3, &beginning()),
        ],
    );
    assert!(hijacked.versions.published().unwrap().is_empty());
    assert!(!hijacked.versions.can_write().unwrap());

    // A later version waits for the first one, then stands.
    let store = self::store(first());
    let (one, two) = (beginning(), made_from(&stricter(), &[&beginning()]));
    receive(&store, [moves_main(3, &two), makes(AUTHOR, 2, &two)]);
    assert!(store.versions.published().unwrap().is_empty());
    receive(&store, [moves_main(1, &one), makes(AUTHOR, 0, &one)]);
    assert_eq!(store.versions.published().unwrap(), [one, two]);

    // A device that runs a later version asks the same of the first one:
    // every version's bundle carries the genesis as it was written.
    assert_eq!(stricter().genesis(), first().genesis());
    let later = self::store(stricter());
    receive(
        &later,
        [makes(AUTHOR, 0, &other_rules), moves_main(1, &other_rules)],
    );
    assert!(later.versions.published().unwrap().is_empty());

    // The author's own device does not begin it another way either, nor
    // with a version that comes from another.
    let fresh = self::store(first());
    assert_eq!(
        refusal(&fresh, AUTHOR, &makes(AUTHOR, 0, &other_rules)),
        Some(VersionRejection::NotTheGenesisRules)
    );
    let after_it = edited("after it", &[&beginning()]);
    receive(
        &fresh,
        [makes(AUTHOR, 0, &beginning()), makes(AUTHOR, 1, &after_it)],
    );
    assert_eq!(
        refusal(&fresh, AUTHOR, &moves_main(2, &after_it)),
        Some(VersionRejection::NotABeginning)
    );
    assert_eq!(refusal(&fresh, AUTHOR, &moves_main(2, &beginning())), None);
}

#[test]
fn a_first_version_published_halfway_can_be_published_again() {
    let store = store(first());
    let halfway = beginning();
    receive(&store, [makes(AUTHOR, 0, &halfway)]);
    assert!(store.versions.published().unwrap().is_empty());

    // The same again, or changed meanwhile.
    let retried = makes(AUTHOR, 1, &halfway);
    assert_eq!(refusal(&store, AUTHOR, &retried), None);
    let changed = edited("changed", &[]);
    receive(
        &store,
        [makes(AUTHOR, 1, &changed), moves_main(2, &changed)],
    );
    assert_eq!(
        store.versions.published().unwrap(),
        std::slice::from_ref(&changed)
    );

    // Nobody asks for anything on the one that was left halfway, nor does
    // `main` go there.
    let stray = edited("stray", &[&halfway]);
    receive(&store, [makes(ANNA, 0, &stray)]);
    let asking = asks("r1", ANNA, 1, &stray);
    assert_eq!(
        refusal(&store, ANNA, &asking),
        Some(VersionRejection::NotFromMain)
    );
    receive(&store, [asking]);
    assert!(store.versions.change_requests().unwrap().is_empty());
    assert_eq!(
        refusal(&store, AUTHOR, &moves_main(3, &halfway)),
        Some(VersionRejection::LeavesMain)
    );
}

#[test]
fn main_never_leaves_a_version_behind() {
    let store = store(first());
    let one = release(&store, 0, &first());
    let two = release(&store, 1, &restyled());
    let beside = edited("beside", &[&one]);
    let after = edited("after", &[&two]);
    let both = edited("both", &[&beside, &two]);
    let refused = |version: &Version| refusal(&store, AUTHOR, &moves_main(9, version));

    assert_eq!(refused(&beside), Some(VersionRejection::UnknownVersion));
    receive(
        &store,
        [
            makes(ANNA, 0, &beside),
            makes(ANNA, 1, &after),
            makes(ANNA, 2, &both),
        ],
    );
    let leaves = Some(VersionRejection::LeavesMain);
    assert_eq!(refused(&beside), leaves);
    assert_eq!(refused(&one), leaves);
    // Where it is already is no version after it.
    assert_eq!(refused(&two), leaves);
    assert_eq!(refused(&after), None);
    assert_eq!(refused(&both), None);

    // One that arrives so is refused, and all that comes after it.
    receive(&store, [moves_main(4, &beside), moves_main(5, &after)]);
    assert_eq!(store.versions.published().unwrap(), [one, two]);
}

#[test]
fn the_versions_topic_is_not_one_of_the_tools() {
    let store = store(first());
    release(&store, 0, &first());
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
    release(&store, 0, &first());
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
    release(&store, 0, &first());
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
    release(&store, 0, &first());
    release(&store, 1, &stricter());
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
    release(&store, 0, &first());
    release(&store, 1, &restyled());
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
        release(&store, 0, &first());
        release(&store, 1, &stricter());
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
    release(&store, 0, &first());
    release(&store, 1, &stricter());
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
    release(&store, 0, &first());
    release(&store, 1, &stricter());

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
        let again = edited("again", &[&newest]);
        receive(store, [makes(AUTHOR, 4, &again)]);
        moves_main(5, &again)
    };
    receive(&store, [again(&store)]);
    assert_eq!(store.versions.published().unwrap().len(), 2);

    // The author's own device does not publish it either.
    let fresh = self::store(stricter());
    release(&fresh, 0, &first());
    release(&fresh, 1, &stricter());
    assert_eq!(
        refusal(&fresh, AUTHOR, &again(&fresh)),
        Some(VersionRejection::RulesCameBack)
    );
    // The rules it has now, with another look, are no change of rules.
    let fresh = self::store(stricter());
    release(&fresh, 0, &first());
    release(&fresh, 1, &stricter());
    release(&fresh, 2, &stricter());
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
    let one = release(&store, 0, &first());
    let waiting = || requests_that_are(&store, RequestState::Waiting);

    let draft = edited("a draft", &[&one]);
    let annas = edited("anna's", &[&draft]);
    receive(
        &store,
        [
            makes(ANNA, 0, &draft),
            makes(ANNA, 1, &annas),
            asks("r1", ANNA, 2, &annas),
        ],
    );
    let requests = store.versions.change_requests().unwrap();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].author, author(ANNA));
    assert_eq!(requests[0].version, annas);
    assert_eq!(requests[0].base, one);

    // Asking is not publishing: the tool's versions are still the author's.
    assert_eq!(
        store.versions.published().unwrap(),
        std::slice::from_ref(&one)
    );

    // Nor does it matter whether what one is on top of was asked for too.
    let bernats = edited("bernat's", &[&annas]);
    let ops = [
        makes("bernat", 0, &bernats),
        asks("r2", "bernat", 1, &bernats),
    ];
    receive(&store, ops);
    let requests = store.versions.change_requests().unwrap();
    let by_bernat = requests.iter().find(|one| one.version == bernats).unwrap();
    assert_eq!(by_bernat.base, one);
    assert_eq!(waiting().len(), 2);

    // Before anything is signed, too.
    let unknown = edited("unknown", &[&one]);
    assert_eq!(
        refusal(&store, "ferran", &asks("r", "ferran", 0, &unknown)),
        Some(VersionRejection::UnknownVersion)
    );
    let from_unknown = makes("ferran", 0, &edited("from it", &[&unknown]));
    assert_eq!(
        refusal(&store, "ferran", &from_unknown),
        Some(VersionRejection::UnknownVersion)
    );
}

#[test]
fn a_request_is_accepted_once_main_has_its_version() {
    let accepted = |store: &ToolStore| requests_that_are(store, RequestState::Accepted);
    let one = beginning();
    let draft = edited("a draft", &[&one]);
    let annas = edited("anna's", &[&draft]);
    let later = edited("anna's later", &[&annas]);
    let asking = [
        makes(ANNA, 0, &draft),
        makes(ANNA, 1, &annas),
        asks("r1", ANNA, 2, &annas),
        // On top of it, before it is answered.
        makes(ANNA, 3, &later),
        asks("r2", ANNA, 4, &later),
    ];

    // As it was asked, with nothing published since: it is the newest one.
    let store = self::store(first());
    release(&store, 0, &first());
    receive(&store, asking.clone());
    assert!(accepted(&store).is_empty());
    receive(&store, [moves_main(2, &annas)]);
    assert_eq!(accepted(&store), op_hashes(&["r1"]));
    let published = store.versions.published().unwrap();
    assert_eq!(published, [one.clone(), annas.clone()]);
    // What it changed is still told from where it began, and what the next
    // one changes from what was taken in.
    let requests = store.versions.change_requests().unwrap();
    assert_eq!(requests[0].base, one);
    assert_eq!(requests[1].base, annas);
    assert_eq!(requests[1].state, RequestState::Waiting);
    receive(&store, [moves_main(3, &later)]);
    assert_eq!(accepted(&store), [op_hash("r1"), op_hash("r2")]);

    // With others published since, in a version made from both.
    let store = self::store(first());
    release(&store, 0, &first());
    receive(&store, asking);
    let two = release(&store, 1, &restyled());
    assert_eq!(store.versions.change_requests().unwrap()[0].base, one);
    let both = edited("both", &[&two, &annas]);
    receive(&store, [makes(AUTHOR, 4, &both), moves_main(5, &both)]);
    assert_eq!(accepted(&store), op_hashes(&["r1"]));
    let requests = store.versions.change_requests().unwrap();
    assert_eq!((&requests[0].base, &requests[1].base), (&one, &annas));
}

#[test]
fn what_names_a_version_waits_for_it() {
    let store = store(first());
    let mut events = store.events();
    let one = beginning();
    let two = made_from(&restyled(), &[&one]);
    let annas = edited("anna's", &[&two]);

    receive(
        &store,
        [
            asks("r1", ANNA, 1, &annas),
            makes(ANNA, 0, &annas),
            moves_main(3, &two),
            makes(AUTHOR, 2, &two),
            makes(AUTHOR, 0, &one),
        ],
    );
    assert!(store.versions.published().unwrap().is_empty());
    assert!(store.versions.change_requests().unwrap().is_empty());
    let nothing_to_tell = std::iter::from_fn(|| events.try_recv().ok())
        .all(|event| event == StoreEvent::OperationTakenIn);
    assert!(nothing_to_tell);

    receive(&store, [moves_main(1, &one)]);
    assert_eq!(
        store.versions.published().unwrap(),
        [one.clone(), two.clone()]
    );
    let told: Vec<Version> = std::iter::from_fn(|| events.try_recv().ok())
        .filter_map(|event| match event {
            StoreEvent::VersionPublished(version) => Some(version),
            StoreEvent::ChangeRequested(request) => Some(request.version),
            _ => None,
        })
        .collect();
    assert_eq!(told, [one, two.clone(), annas]);

    // Whatever comes after a refused one is refused when it arrives or
    // after.
    let bernats = edited("bernat's", &[&two]);
    receive(
        &store,
        [
            asks("r2", "bernat", 2, &bernats),
            makes("bernat", 1, &bernats),
            decline("x0", "bernat", 0, "r1"),
        ],
    );
    assert_eq!(store.versions.change_requests().unwrap().len(), 1);
}

#[test]
fn the_order_versions_arrive_in_changes_nothing() {
    let one = beginning();
    let two = made_from(&restyled(), &[&one]);
    let draft = edited("a draft", &[&one]);
    let annas = edited("anna's", &[&draft]);
    let halfway = edited("halfway", &[]);
    let stray = edited("stray", &[&halfway]);
    let both = edited("both", &[&two, &annas, &halfway]);
    let later = edited("anna's later", &[&annas]);
    let bernats = edited("bernat's", &[&both]);
    let nowhere = edited("nowhere", &[&edited("unknown", &[&one])]);
    let arrivals = [
        makes(AUTHOR, 0, &halfway),
        makes(AUTHOR, 1, &one),
        moves_main(2, &one),
        makes(AUTHOR, 3, &two),
        moves_main(4, &two),
        makes(ANNA, 0, &draft),
        makes(ANNA, 1, &annas),
        asks("r1", ANNA, 2, &annas),
        makes(AUTHOR, 5, &both),
        moves_main(6, &both),
        makes(ANNA, 3, &later),
        asks("r2", ANNA, 4, &later),
        makes("bernat", 0, &bernats),
        asks("r3", "bernat", 1, &bernats),
        decline("d1", AUTHOR, 7, "r3"),
        // The same edit, made by someone else too.
        makes("dolors", 0, &bernats),
        asks("r4", "dolors", 1, &bernats),
        // From a version nobody published.
        makes("carme", 0, &nowhere),
        asks("x1", "carme", 1, &nowhere),
        // From a first version the author left halfway, and took in later.
        makes("ferran", 0, &stray),
        asks("x2", "ferran", 1, &stray),
        // Someone who begins the tool again.
        makes("pere", 0, &one),
        makes("pere", 1, &edited("pere's", &[&one])),
    ];
    let after = |order: &[usize]| {
        let store = store(first());
        receive(&store, order.iter().map(|&index| arrivals[index].clone()));
        (
            store.versions.published().unwrap(),
            store.versions.change_requests().unwrap(),
        )
    };
    let in_order = after(&(0..arrivals.len()).collect::<Vec<_>>());
    assert_eq!(in_order.0, [one.clone(), two, both.clone()]);
    let mut asked: Vec<_> = in_order
        .1
        .iter()
        .map(|request| (request.hash, request.state, request.base.clone()))
        .collect();
    let mut expected = [
        (op_hash("r1"), RequestState::Accepted, one),
        (op_hash("r2"), RequestState::Waiting, annas),
        (op_hash("r3"), RequestState::Declined, both.clone()),
        (op_hash("r4"), RequestState::Waiting, both),
    ];
    asked.sort_by_key(|(hash, ..)| *hash);
    expected.sort_by_key(|(hash, ..)| *hash);
    assert_eq!(asked, expected);
    for seed in 0..200 {
        let order = shuffled(arrivals.len(), seed);
        assert_eq!(after(&order), in_order, "{order:?}");
    }
}

#[test]
fn the_author_publishes_versions_and_does_not_ask() {
    let store = store(first());
    let one = release(&store, 0, &first());
    let own = edited("own", &[&one]);
    receive(&store, [makes(AUTHOR, 2, &own)]);
    let asking = asks("r1", AUTHOR, 3, &own);
    assert_eq!(
        refusal(&store, AUTHOR, &asking),
        Some(VersionRejection::AuthorAsks)
    );
    receive(&store, [asking]);
    assert!(store.versions.change_requests().unwrap().is_empty());
}

fn decline(hash: &str, by: &str, seq: u64, change_request: &str) -> ReceivedVersionOp {
    let decline = VersionOp::Decline {
        change_request: op_hash(change_request),
    };
    in_versions(hash, by, seq, decline)
}

#[test]
fn the_author_declines_a_request_that_waits() {
    let store = store(first());
    let one = release(&store, 0, &first());
    let annas = edited("anna's", &[&one]);
    let bernats = edited("bernat's", &[&one]);
    receive(
        &store,
        [
            makes(ANNA, 0, &annas),
            asks("r1", ANNA, 1, &annas),
            makes("bernat", 0, &bernats),
            asks("r2", "bernat", 1, &bernats),
        ],
    );
    let answers_nothing = Some(VersionRejection::AnswersNothing);
    let declining = |request: &str| refusal(&store, AUTHOR, &decline("d", AUTHOR, 2, request));

    // Only the author declines, and only a request.
    receive(&store, [decline("d0", ANNA, 2, "r1")]);
    assert_eq!(declining(&format!("{AUTHOR}-0")), answers_nothing);
    assert_eq!(requests_that_are(&store, RequestState::Waiting).len(), 2);

    receive(&store, [decline("d1", AUTHOR, 2, "r1")]);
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
    receive(&store, [moves_main(3, &annas)]);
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
    release(&store, 0, &first());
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

    release(&store, 0, &first());
    assert_eq!(wanted(ANNA), [bundle_of(&first())]);

    // A newer version's bundle takes the place of the one before it.
    release(&store, 1, &restyled());
    assert_eq!(wanted(ANNA), [bundle_of(&restyled())]);

    // A change request's bundle only reaches the tool's author and whoever
    // asked, with that of the version it was made from, which others may
    // have let go. Those of the versions in between reach nobody.
    let one = beginning();
    let draft = edited("a draft", &[&one]);
    let asked = edited("anna's", &[&draft]);
    receive(
        &store,
        [
            makes(ANNA, 0, &draft),
            makes(ANNA, 1, &asked),
            asks("r1", ANNA, 2, &asked),
        ],
    );
    let requested = (asked.bundle, author(ANNA));
    let base = (one.bundle, author(ANNA));
    assert_eq!(wanted(ANNA), [bundle_of(&restyled()), requested, base]);
    assert_eq!(wanted(AUTHOR), [bundle_of(&restyled()), requested, base]);
    assert_eq!(wanted("bernat"), [bundle_of(&restyled())]);
    // Once answered there is nothing left to compare.
    receive(&store, [decline("d1", AUTHOR, 4, "r1")]);
    assert_eq!(wanted(AUTHOR), [bundle_of(&restyled()), requested]);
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

    release(&store, 0, &first());
    assert_eq!(hashes(&store, &topic), op_hashes(&["a1"]));
    // The version, and `main` moving to it.
    assert_eq!(taken_in(), 2);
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

#[test]
#[ignore = "a measurement, not a check"]
fn how_long_many_saves_take() {
    let store = store(first());
    let mut newest = release(&store, 0, &first());
    let mut seq = 2;
    for nth in 0..100 {
        for save in 0..50 {
            newest = edited(&format!("{nth}-{save}"), &[&newest]);
            receive(&store, [makes(AUTHOR, seq, &newest)]);
            seq += 1;
        }
        receive(&store, [moves_main(seq, &newest)]);
        seq += 1;
    }
    for nth in 0..20 {
        let (by, asked) = (format!("p{nth}"), edited(&format!("p{nth}"), &[&newest]));
        receive(
            &store,
            [
                makes(&by, 0, &asked),
                asks(&format!("r{nth}"), &by, 1, &asked),
            ],
        );
    }
    let topic = items(&store);
    let began = std::time::Instant::now();
    for _ in 0..50 {
        let text = json!({ "text": "pa" });
        store
            .draft(&topic, &author("pau"), "add-item", text, Vec::new())
            .unwrap();
    }
    println!("writing takes {:?}", began.elapsed() / 50);
    let began = std::time::Instant::now();
    assert_eq!(store.versions.change_requests().unwrap().len(), 20);
    println!("listing 20 change requests takes {:?}", began.elapsed());
    let began = std::time::Instant::now();
    store.versions.bundles_wanted(&author(AUTHOR)).unwrap();
    println!("what the author's device keeps takes {:?}", began.elapsed());
    let began = std::time::Instant::now();
    for nth in 20..420 {
        let (by, asked) = (format!("p{nth}"), edited(&format!("p{nth}"), &[&newest]));
        let ops = [
            makes(&by, 0, &asked),
            asks(&format!("r{nth}"), &by, 1, &asked),
        ];
        receive(&store, ops);
    }
    println!("400 more arriving takes {:?}", began.elapsed());
}
