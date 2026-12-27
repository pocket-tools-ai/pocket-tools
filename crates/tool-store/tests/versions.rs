mod fixtures;

use std::sync::Arc;

use fixtures::{author, op_hash, shuffled, whole_logs};
use serde_json::json;
use tool::{
    Author, BundleHash, GenesisNonce, Op, OpHash, RulesHash, Tool, TopicId, WrittenOp,
    testing::TestTool,
};
use tool_store::{
    Branch, Database, MAX_SUMMARY_CHARS, MAX_TITLE_CHARS, OwnPreviousOp, ReceivedOp,
    ReceivedVersionOp, RequestState, StoreError, StoreEvent, ToolStore, Version, VersionOp,
    VersionRejection, WriteRejection,
};

const AUTHOR: &str = "the author";
const ANNA: &str = "anna";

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

fn first() -> Arc<Tool> {
    Arc::new(
        list(ANY_TEXT, "<h1>Hola</h1>")
            .bundle()
            .with_genesis_of(author(AUTHOR), GenesisNonce::from([0; 16]))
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

fn restyled() -> Arc<Tool> {
    after(&first(), ANY_TEXT, "<h1>Llista</h1>")
}

fn stricter() -> Arc<Tool> {
    after(&first(), SHORT_TEXT, "<h1>Hola</h1>")
}

fn rules(tool: &Tool) -> RulesHash {
    tool.rules_hash()
}

fn store(tool: Arc<Tool>) -> ToolStore {
    ToolStore::new(tool, Database::open_in_memory().unwrap()).unwrap()
}

fn in_versions(hash: &str, by: &str, seq: u64, op: VersionOp) -> ReceivedVersionOp {
    ReceivedVersionOp {
        hash: op_hash(hash),
        author: author(by),
        seq,
        timestamp: seq,
        op,
    }
}

fn version_with_bundle_of(tool: &Tool, parents: &[&Version]) -> Version {
    Version {
        bundle: tool.bundle().hash(),
        rules: tool.rules_hash(),
        parents: parents.iter().map(|parent| parent.hash()).collect(),
    }
}

fn first_version() -> Version {
    version_with_bundle_of(&first(), &[])
}

fn edited_version(edit: &str, parents: &[&Version]) -> Version {
    Version {
        bundle: BundleHash::of(edit.as_bytes()),
        ..version_with_bundle_of(&first(), parents)
    }
}

fn version_op(by: &str, seq: u64, version: &Version) -> ReceivedVersionOp {
    let op = VersionOp::Version(version.clone());
    in_versions(&format!("{by}-{seq}"), by, seq, op)
}

fn set_main_head_op(seq: u64, version: &Version) -> ReceivedVersionOp {
    let set_head = VersionOp::SetBranchHead {
        branch: Branch::Main,
        version: version.hash(),
    };
    in_versions(&format!("{AUTHOR}-{seq}"), AUTHOR, seq, set_head)
}

fn change_request_op(hash: &str, by: &str, seq: u64, version: &Version) -> ReceivedVersionOp {
    let version = version.hash();
    ReceivedVersionOp {
        timestamp: 100 + seq,
        ..in_versions(
            hash,
            by,
            seq,
            VersionOp::ChangeRequest {
                version,
                title: format!("Title of {hash}"),
                summary: format!("Summary of {hash}"),
            },
        )
    }
}

fn receive(store: &ToolStore, ops: impl IntoIterator<Item = ReceivedVersionOp>) {
    for op in ops {
        store.receive_version(&op).unwrap();
    }
}

fn release(store: &ToolStore, version_index: u64, tool: &Tool) -> Version {
    let published = store.versions.published().unwrap();
    let version = version_with_bundle_of(tool, &published.last().into_iter().collect::<Vec<_>>());
    let ops = [
        version_op(AUTHOR, 2 * version_index, &version),
        set_main_head_op(2 * version_index + 1, &version),
    ];
    receive(store, ops);
    version
}

fn rejection_of(store: &ToolStore, by: &str, op: &ReceivedVersionOp) -> Option<VersionRejection> {
    match store
        .versions
        .validate_version_op_to_write(&author(by), &op.op)
    {
        Ok(()) => None,
        Err(StoreError::Rejected(WriteRejection::Version(rejection))) => Some(rejection),
        Err(error) => panic!("{error}"),
    }
}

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
    store
        .topics
        .subscribe_to_public_topic("items", "")
        .unwrap()
        .id()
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
    let annas = edited_version("anna's", &[&one]);
    receive(&store, [version_op(ANNA, 0, &annas)]);
    let by_anna = ReceivedVersionOp {
        author: author(ANNA),
        ..set_main_head_op(1, &annas)
    };
    assert_eq!(
        rejection_of(&store, ANNA, &by_anna),
        Some(VersionRejection::NotTheAuthor)
    );
    receive(&store, [by_anna]);
    assert_eq!(store.versions.published().unwrap(), [one]);

    let fresh = self::store(first());
    let begins = version_op(AUTHOR, 0, &first_version());
    assert_eq!(
        rejection_of(&fresh, ANNA, &begins),
        Some(VersionRejection::RootNotByTheAuthor)
    );
    assert_eq!(rejection_of(&fresh, AUTHOR, &begins), None);
}

#[test]
fn a_tools_versions_begin_with_the_rules_its_genesis_names() {
    let other_rules = version_with_bundle_of(&stricter(), &[]);
    let hijacked = store(first());
    receive(
        &hijacked,
        [
            version_op(AUTHOR, 0, &other_rules),
            set_main_head_op(1, &other_rules),
            version_op(AUTHOR, 2, &first_version()),
            set_main_head_op(3, &first_version()),
        ],
    );
    assert!(hijacked.versions.published().unwrap().is_empty());
    assert!(!hijacked.versions.can_write().unwrap());

    let store = self::store(first());
    let (one, two) = (
        first_version(),
        version_with_bundle_of(&stricter(), &[&first_version()]),
    );
    receive(
        &store,
        [set_main_head_op(3, &two), version_op(AUTHOR, 2, &two)],
    );
    assert!(store.versions.published().unwrap().is_empty());
    receive(
        &store,
        [set_main_head_op(1, &one), version_op(AUTHOR, 0, &one)],
    );
    assert_eq!(store.versions.published().unwrap(), [one, two]);

    assert_eq!(stricter().genesis(), first().genesis());
    let later = self::store(stricter());
    receive(
        &later,
        [
            version_op(AUTHOR, 0, &other_rules),
            set_main_head_op(1, &other_rules),
        ],
    );
    assert!(later.versions.published().unwrap().is_empty());

    let fresh = self::store(first());
    assert_eq!(
        rejection_of(&fresh, AUTHOR, &version_op(AUTHOR, 0, &other_rules)),
        Some(VersionRejection::NotTheGenesisRules)
    );
    let after_it = edited_version("after it", &[&first_version()]);
    receive(
        &fresh,
        [
            version_op(AUTHOR, 0, &first_version()),
            version_op(AUTHOR, 1, &after_it),
        ],
    );
    assert_eq!(
        rejection_of(&fresh, AUTHOR, &set_main_head_op(2, &after_it)),
        Some(VersionRejection::FirstVersionHasParents)
    );
    assert_eq!(
        rejection_of(&fresh, AUTHOR, &set_main_head_op(2, &first_version())),
        None
    );
}

#[test]
fn a_first_version_published_halfway_can_be_published_again() {
    let store = store(first());
    let halfway = first_version();
    receive(&store, [version_op(AUTHOR, 0, &halfway)]);
    assert!(store.versions.published().unwrap().is_empty());

    let retried = version_op(AUTHOR, 1, &halfway);
    assert_eq!(rejection_of(&store, AUTHOR, &retried), None);
    let changed = edited_version("changed", &[]);
    receive(
        &store,
        [
            version_op(AUTHOR, 1, &changed),
            set_main_head_op(2, &changed),
        ],
    );
    assert_eq!(
        store.versions.published().unwrap(),
        std::slice::from_ref(&changed)
    );

    let stray = edited_version("stray", &[&halfway]);
    receive(&store, [version_op(ANNA, 0, &stray)]);
    let asking = change_request_op("r1", ANNA, 1, &stray);
    assert_eq!(
        rejection_of(&store, ANNA, &asking),
        Some(VersionRejection::NotADescendantOfTheFirstVersion)
    );
    receive(&store, [asking]);
    assert!(store.versions.change_requests().unwrap().is_empty());
    assert_eq!(
        rejection_of(&store, AUTHOR, &set_main_head_op(3, &halfway)),
        Some(VersionRejection::NotADescendantOfMain)
    );
}

#[test]
fn main_never_leaves_a_version_behind() {
    let store = store(first());
    let one = release(&store, 0, &first());
    let two = release(&store, 1, &restyled());
    let beside = edited_version("beside", &[&one]);
    let after = edited_version("after", &[&two]);
    let both = edited_version("both", &[&beside, &two]);
    let refused = |version: &Version| rejection_of(&store, AUTHOR, &set_main_head_op(9, version));

    assert_eq!(refused(&beside), Some(VersionRejection::UnknownVersion));
    receive(
        &store,
        [
            version_op(AUTHOR, 4, &beside),
            version_op(AUTHOR, 5, &after),
            version_op(AUTHOR, 6, &both),
        ],
    );
    let leaves = Some(VersionRejection::NotADescendantOfMain);
    assert_eq!(refused(&beside), leaves);
    assert_eq!(refused(&one), leaves);
    assert_eq!(refused(&two), leaves);
    assert_eq!(refused(&after), None);
    assert_eq!(refused(&both), None);

    receive(
        &store,
        [set_main_head_op(7, &beside), set_main_head_op(8, &after)],
    );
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
    let forged =
        store.validate_op_to_write(&versions, &author(AUTHOR), "version", json!({}), Vec::new());
    assert!(matches!(forged, Err(StoreError::UnknownTopic(_))));
    assert!(
        store
            .topics
            .subscribe_to_public_topic("$versions", "")
            .is_err()
    );
}

#[test]
fn nothing_is_written_or_read_until_a_version_has_its_rules() {
    let store = store(first());
    let topic = items(&store);
    let unready = store.validate_op_to_write(
        &topic,
        &author(ANNA),
        "add-item",
        json!({ "text": "pa" }),
        Vec::new(),
    );
    assert!(matches!(unready, Err(StoreError::NoVersion)));

    store
        .receive(&topic, &add_item("a1", 0, "pa", rules(&first())))
        .unwrap();
    assert!(hashes(&store, &topic).is_empty());
    release(&store, 0, &first());
    assert_eq!(hashes(&store, &topic), op_hashes(&["a1"]));

    store
        .validate_op_to_write(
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
    store
        .receive(&topic, &add_item("a1", 0, long, rules(&first())))
        .unwrap();
    assert_eq!(hashes(&store, &topic), op_hashes(&["a1"]));
    store
        .receive(&topic, &add_item("a2", 1, long, rules(&stricter())))
        .unwrap();
    assert_eq!(hashes(&store, &topic), op_hashes(&["a1"]));
    let read = whole_logs(&store, &topic).remove(0).ops.remove(0);
    assert_eq!(read.written.rules, rules(&first()));
    assert!(stricter().rules(&read.written.rules).is_some());
    let draft = |by: &str, text: &str| {
        store.validate_op_to_write(
            &topic,
            &author(by),
            "add-item",
            json!({ "text": text }),
            Vec::new(),
        )
    };
    assert!(matches!(
        draft("pau", long),
        Err(StoreError::Rejected(WriteRejection::Rules(_)))
    ));
    assert!(draft("pau", "pa").is_ok());
    assert!(matches!(
        draft(ANNA, "pa"),
        Err(StoreError::Rejected(WriteRejection::AfterOwnPreviousOp(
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
        store
            .receive(&topic, &add_item("a2", 1, "ous", rules(&stricter())))
            .unwrap();
        assert_eq!(hashes(&store, &topic), op_hashes(&["a1"]));
        store
            .validate_op_to_write(
                &topic,
                &author("pau"),
                "add-item",
                json!({ "text": "un text llarg" }),
                Vec::new(),
            )
            .unwrap();
        topic
    };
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
    let mut names_later = add_item("b1", 0, "ous", old);
    names_later.op.written.author = author("bernat");
    names_later.op.written.op_type = "remove-item".to_string();
    names_later.op.written.payload = json!({ "item": op_hash("a1") });
    store.receive(&topic, &names_later).unwrap();
    assert_eq!(hashes(&store, &topic), op_hashes(&["a1"]));
    let mut names_same = names_later.clone();
    names_same.op.hash = op_hash("d1");
    names_same.op.written.author = author("dolors");
    names_same.op.written.rules = new;
    store.receive(&topic, &names_same).unwrap();
    assert_eq!(hashes(&store, &topic), op_hashes(&["a1", "d1"]));
    store
        .receive(&topic, &add_item("a2", 1, "ous", old))
        .unwrap();
    assert_eq!(hashes(&store, &topic), op_hashes(&["a1", "d1"]));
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

    let came_back = list(ANY_TEXT, "<h1>Hola</h1>")
        .bundle()
        .as_version_after(&stricter())
        .compile();
    assert!(came_back.is_err());
    let again = |store: &ToolStore| {
        let newest = store.versions.published().unwrap().pop().unwrap();
        let again = edited_version("again", &[&newest]);
        receive(store, [version_op(AUTHOR, 4, &again)]);
        set_main_head_op(5, &again)
    };
    receive(&store, [again(&store)]);
    assert_eq!(store.versions.published().unwrap().len(), 2);

    let fresh = self::store(stricter());
    release(&fresh, 0, &first());
    release(&fresh, 1, &stricter());
    assert_eq!(
        rejection_of(&fresh, AUTHOR, &again(&fresh)),
        Some(VersionRejection::RulesCameBack)
    );
    let fresh = self::store(stricter());
    release(&fresh, 0, &first());
    release(&fresh, 1, &stricter());
    release(&fresh, 2, &stricter());
    let published = fresh.versions.published().unwrap();
    assert_eq!(published.len(), 3);
    assert_eq!(published[1].rules, published[2].rules);
}

fn requests_in_state(store: &ToolStore, state: RequestState) -> Vec<OpHash> {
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
    let waiting = || requests_in_state(&store, RequestState::Waiting);

    let draft = edited_version("a draft", &[&one]);
    let annas = edited_version("anna's", &[&draft]);
    receive(
        &store,
        [
            version_op(ANNA, 0, &draft),
            version_op(ANNA, 1, &annas),
            change_request_op("r1", ANNA, 2, &annas),
        ],
    );
    let requests = store.versions.change_requests().unwrap();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].author, author(ANNA));
    assert_eq!(requests[0].version, annas);
    assert_eq!(requests[0].merge_base, one);

    assert_eq!(
        store.versions.published().unwrap(),
        std::slice::from_ref(&one)
    );

    let bernats = edited_version("bernat's", &[&annas]);
    let ops = [
        version_op("bernat", 0, &bernats),
        change_request_op("r2", "bernat", 1, &bernats),
    ];
    receive(&store, ops);
    let requests = store.versions.change_requests().unwrap();
    let by_bernat = requests.iter().find(|one| one.version == bernats).unwrap();
    assert_eq!(by_bernat.merge_base, one);
    assert_eq!(waiting().len(), 2);

    let unknown = edited_version("unknown", &[&one]);
    assert_eq!(
        rejection_of(
            &store,
            "ferran",
            &change_request_op("r", "ferran", 0, &unknown)
        ),
        Some(VersionRejection::UnknownVersion)
    );
    let from_unknown = version_op("ferran", 0, &edited_version("from it", &[&unknown]));
    assert_eq!(
        rejection_of(&store, "ferran", &from_unknown),
        Some(VersionRejection::UnknownVersion)
    );
}

#[test]
fn a_request_is_accepted_once_main_has_its_version() {
    let accepted = |store: &ToolStore| requests_in_state(store, RequestState::Accepted);
    let one = first_version();
    let draft = edited_version("a draft", &[&one]);
    let annas = edited_version("anna's", &[&draft]);
    let later = edited_version("anna's later", &[&annas]);
    let asking = [
        version_op(ANNA, 0, &draft),
        version_op(ANNA, 1, &annas),
        change_request_op("r1", ANNA, 2, &annas),
        version_op(ANNA, 3, &later),
        change_request_op("r2", ANNA, 4, &later),
    ];

    let store = self::store(first());
    release(&store, 0, &first());
    receive(&store, asking.clone());
    assert!(accepted(&store).is_empty());
    let taking_in = [
        version_op(AUTHOR, 2, &draft),
        version_op(AUTHOR, 3, &annas),
        set_main_head_op(4, &annas),
    ];
    receive(&store, taking_in);
    assert_eq!(accepted(&store), op_hashes(&["r1"]));
    let published = store.versions.published().unwrap();
    assert_eq!(published, [one.clone(), annas.clone()]);
    let requests = store.versions.change_requests().unwrap();
    assert_eq!(requests[0].merge_base, one);
    assert_eq!(requests[1].merge_base, annas);
    assert_eq!(requests[1].state, RequestState::Waiting);
    receive(
        &store,
        [version_op(AUTHOR, 5, &later), set_main_head_op(6, &later)],
    );
    assert_eq!(accepted(&store), [op_hash("r1"), op_hash("r2")]);

    let store = self::store(first());
    release(&store, 0, &first());
    receive(&store, asking);
    let two = release(&store, 1, &restyled());
    assert_eq!(store.versions.change_requests().unwrap()[0].merge_base, one);
    let both = edited_version("both", &[&two, &annas]);
    let taking_in = [
        version_op(AUTHOR, 4, &draft),
        version_op(AUTHOR, 5, &annas),
        version_op(AUTHOR, 6, &both),
        set_main_head_op(7, &both),
    ];
    receive(&store, taking_in);
    assert_eq!(accepted(&store), op_hashes(&["r1"]));
    let requests = store.versions.change_requests().unwrap();
    assert_eq!(
        (&requests[0].merge_base, &requests[1].merge_base),
        (&one, &annas)
    );
}

#[test]
fn the_authors_log_is_enough_to_follow_main() {
    let one = first_version();
    let draft = edited_version("a draft", &[&one]);
    let annas = edited_version("anna's", &[&draft]);
    let next = edited_version("next", &[&annas]);

    let store = store(first());
    release(&store, 0, &first());
    receive(
        &store,
        [
            version_op(ANNA, 0, &draft),
            version_op(ANNA, 1, &annas),
            change_request_op("r1", ANNA, 2, &annas),
        ],
    );
    let missing_from_authors_log = |version: &Version| {
        store
            .versions
            .history_missing_from_log_of(&author(AUTHOR), version.hash())
            .unwrap()
    };
    assert_eq!(
        missing_from_authors_log(&annas),
        [draft.clone(), annas.clone()]
    );
    assert!(missing_from_authors_log(&one).is_empty());
    assert_eq!(
        rejection_of(&store, AUTHOR, &set_main_head_op(2, &annas)),
        Some(VersionRejection::UnknownVersion)
    );
    receive(&store, [version_op(AUTHOR, 2, &draft)]);
    assert_eq!(
        missing_from_authors_log(&annas),
        std::slice::from_ref(&annas)
    );

    let authors = [
        version_op(AUTHOR, 0, &one),
        set_main_head_op(1, &one),
        version_op(AUTHOR, 2, &draft),
        version_op(AUTHOR, 3, &annas),
        set_main_head_op(4, &annas),
        version_op(AUTHOR, 5, &next),
        set_main_head_op(6, &next),
    ];
    let forked = [
        version_op(ANNA, 0, &draft),
        ReceivedVersionOp {
            hash: op_hash("in its place"),
            ..version_op(ANNA, 0, &edited_version("another", &[&one]))
        },
    ];
    for annas_log in [Vec::new(), forked.to_vec()] {
        let store = self::store(first());
        receive(&store, annas_log);
        receive(&store, authors.clone());
        assert_eq!(
            store.versions.published().unwrap(),
            [one.clone(), annas.clone(), next.clone()]
        );
    }
}

#[test]
fn a_version_puts_two_together_at_most() {
    let store = store(first());
    let one = release(&store, 0, &first());
    let (a, b) = (edited_version("a", &[&one]), edited_version("b", &[&one]));
    receive(&store, [version_op(ANNA, 0, &a), version_op(ANNA, 1, &b)]);
    let refused = |parents: &[&Version]| {
        rejection_of(
            &store,
            ANNA,
            &version_op(ANNA, 2, &edited_version("together", parents)),
        )
    };
    assert_eq!(refused(&[&a, &b]), None);
    let too_many = Some(VersionRejection::TooManyParents);
    assert_eq!(refused(&[&a, &b, &one]), too_many);
    assert_eq!(refused(&[&a, &a]), too_many);
}

#[test]
fn what_names_a_version_waits_for_it() {
    let store = store(first());
    let mut events = store.events();
    let one = first_version();
    let two = version_with_bundle_of(&restyled(), &[&one]);
    let annas = edited_version("anna's", &[&two]);

    receive(
        &store,
        [
            change_request_op("r1", ANNA, 1, &annas),
            version_op(ANNA, 0, &annas),
            set_main_head_op(3, &two),
            version_op(AUTHOR, 2, &two),
            version_op(AUTHOR, 0, &one),
        ],
    );
    assert!(store.versions.published().unwrap().is_empty());
    assert!(store.versions.change_requests().unwrap().is_empty());
    let nothing_to_tell = std::iter::from_fn(|| events.try_recv().ok())
        .all(|event| event == StoreEvent::OperationIngested);
    assert!(nothing_to_tell);

    receive(&store, [set_main_head_op(1, &one)]);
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

    let bernats = edited_version("bernat's", &[&two]);
    receive(
        &store,
        [
            change_request_op("r2", "bernat", 2, &bernats),
            version_op("bernat", 1, &bernats),
            decline_op("x0", "bernat", 0, "r1"),
        ],
    );
    assert_eq!(store.versions.change_requests().unwrap().len(), 1);
}

#[test]
fn the_order_versions_arrive_in_changes_nothing() {
    let one = first_version();
    let two = version_with_bundle_of(&restyled(), &[&one]);
    let draft = edited_version("a draft", &[&one]);
    let annas = edited_version("anna's", &[&draft]);
    let halfway = edited_version("halfway", &[]);
    let stray = edited_version("stray", &[&halfway]);
    let both = edited_version("both", &[&two, &annas]);
    let with_halfway = edited_version("with halfway", &[&both, &halfway]);
    let later = edited_version("anna's later", &[&annas]);
    let bernats = edited_version("bernat's", &[&both]);
    let nowhere = edited_version("nowhere", &[&edited_version("unknown", &[&one])]);
    let arrivals = [
        version_op(AUTHOR, 0, &halfway),
        version_op(AUTHOR, 1, &one),
        set_main_head_op(2, &one),
        version_op(AUTHOR, 3, &two),
        set_main_head_op(4, &two),
        version_op(ANNA, 0, &draft),
        version_op(ANNA, 1, &annas),
        change_request_op("r1", ANNA, 2, &annas),
        version_op(AUTHOR, 5, &draft),
        version_op(AUTHOR, 6, &annas),
        version_op(AUTHOR, 7, &both),
        set_main_head_op(8, &both),
        version_op(AUTHOR, 9, &with_halfway),
        set_main_head_op(10, &with_halfway),
        version_op(ANNA, 3, &later),
        change_request_op("r2", ANNA, 4, &later),
        version_op("bernat", 0, &bernats),
        change_request_op("r3", "bernat", 1, &bernats),
        decline_op("d1", AUTHOR, 11, "r3"),
        version_op("dolors", 0, &bernats),
        change_request_op("r4", "dolors", 1, &bernats),
        version_op("carme", 0, &nowhere),
        change_request_op("x1", "carme", 1, &nowhere),
        version_op("ferran", 0, &stray),
        change_request_op("x2", "ferran", 1, &stray),
        version_op("pere", 0, &one),
        version_op("pere", 1, &edited_version("pere's", &[&one])),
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
    assert_eq!(in_order.0, [one.clone(), two, both.clone(), with_halfway]);
    let mut asked: Vec<_> = in_order
        .1
        .iter()
        .map(|request| (request.hash, request.state, request.merge_base.clone()))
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
    let own = edited_version("own", &[&one]);
    receive(&store, [version_op(AUTHOR, 2, &own)]);
    let asking = change_request_op("r1", AUTHOR, 3, &own);
    assert_eq!(
        rejection_of(&store, AUTHOR, &asking),
        Some(VersionRejection::AuthorAsks)
    );
    receive(&store, [asking]);
    assert!(store.versions.change_requests().unwrap().is_empty());
}

fn decline_op(hash: &str, by: &str, seq: u64, change_request: &str) -> ReceivedVersionOp {
    let decline = VersionOp::Decline {
        change_request: op_hash(change_request),
    };
    in_versions(hash, by, seq, decline)
}

#[test]
fn the_author_declines_a_request_that_waits() {
    let store = store(first());
    let one = release(&store, 0, &first());
    let annas = edited_version("anna's", &[&one]);
    let bernats = edited_version("bernat's", &[&one]);
    receive(
        &store,
        [
            version_op(ANNA, 0, &annas),
            change_request_op("r1", ANNA, 1, &annas),
            version_op("bernat", 0, &bernats),
            change_request_op("r2", "bernat", 1, &bernats),
        ],
    );
    let answers_nothing = Some(VersionRejection::AnswersNothing);
    let declining =
        |request: &str| rejection_of(&store, AUTHOR, &decline_op("d", AUTHOR, 2, request));

    receive(&store, [decline_op("d0", ANNA, 2, "r1")]);
    assert_eq!(declining(&format!("{AUTHOR}-0")), answers_nothing);
    assert_eq!(requests_in_state(&store, RequestState::Waiting).len(), 2);

    receive(&store, [decline_op("d1", AUTHOR, 2, "r1")]);
    assert_eq!(
        requests_in_state(&store, RequestState::Declined),
        op_hashes(&["r1"])
    );
    assert_eq!(
        requests_in_state(&store, RequestState::Waiting),
        op_hashes(&["r2"])
    );
    assert_eq!(declining("r1"), answers_nothing);

    receive(
        &store,
        [version_op(AUTHOR, 3, &annas), set_main_head_op(4, &annas)],
    );
    assert_eq!(
        requests_in_state(&store, RequestState::Accepted),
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
        reopened.topics.subscribe_to_public_topic("items", ""),
        Err(StoreError::UnknownTopicType(_))
    ));
    assert!(reopened.topics.subscribed().unwrap().is_empty());
}

#[test]
fn a_device_wants_the_newest_bundle_and_the_requests_that_are_its_business() {
    let store = store(first());
    let wanted = |me: &str| -> Vec<(BundleHash, Author)> {
        let wanted = store.versions.list_needed_bundles(&author(me)).unwrap();
        wanted
            .into_iter()
            .map(|wanted| (wanted.bundle, wanted.author))
            .collect()
    };
    let bundle_of = |tool: &Tool| (tool.bundle().hash(), author(AUTHOR));
    assert!(wanted(ANNA).is_empty());

    release(&store, 0, &first());
    assert_eq!(wanted(ANNA), [bundle_of(&first())]);

    release(&store, 1, &restyled());
    assert_eq!(wanted(ANNA), [bundle_of(&restyled())]);

    let one = first_version();
    let draft = edited_version("a draft", &[&one]);
    let asked = edited_version("anna's", &[&draft]);
    receive(
        &store,
        [
            version_op(ANNA, 0, &draft),
            version_op(ANNA, 1, &asked),
            change_request_op("r1", ANNA, 2, &asked),
        ],
    );
    let requested = (asked.bundle, author(ANNA));
    let base = (one.bundle, author(ANNA));
    assert_eq!(wanted(ANNA), [bundle_of(&restyled()), requested, base]);
    assert_eq!(wanted(AUTHOR), [bundle_of(&restyled()), requested, base]);
    assert_eq!(wanted("bernat"), [bundle_of(&restyled())]);
    receive(&store, [decline_op("d1", AUTHOR, 4, "r1")]);
    assert_eq!(wanted(AUTHOR), [bundle_of(&restyled()), requested]);
}

#[test]
fn every_operation_taken_in_is_told_valid_yet_or_not() {
    let store = store(first());
    let mut events = store.events();
    let mut taken_in = || {
        std::iter::from_fn(|| events.try_recv().ok())
            .filter(|event| *event == StoreEvent::OperationIngested)
            .count()
    };
    let topic = items(&store);
    let waiting = add_item("a1", 0, "pa", rules(&first()));
    store.receive(&topic, &waiting).unwrap();
    assert!(hashes(&store, &topic).is_empty());
    assert_eq!(taken_in(), 1);

    release(&store, 0, &first());
    assert_eq!(hashes(&store, &topic), op_hashes(&["a1"]));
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
    store
        .stored_blobs
        .save_stored_blob(&plain, &in_the_open)
        .unwrap();
    store
        .stored_blobs
        .save_stored_blob(&encrypted, &for_the_topic)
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
            newest = edited_version(&format!("{nth}-{save}"), &[&newest]);
            receive(&store, [version_op(AUTHOR, seq, &newest)]);
            seq += 1;
        }
        receive(&store, [set_main_head_op(seq, &newest)]);
        seq += 1;
    }
    for nth in 0..20 {
        let (by, asked) = (
            format!("p{nth}"),
            edited_version(&format!("p{nth}"), &[&newest]),
        );
        receive(
            &store,
            [
                version_op(&by, 0, &asked),
                change_request_op(&format!("r{nth}"), &by, 1, &asked),
            ],
        );
    }
    let topic = items(&store);
    let began = std::time::Instant::now();
    for _ in 0..50 {
        let text = json!({ "text": "pa" });
        store
            .validate_op_to_write(&topic, &author("pau"), "add-item", text, Vec::new())
            .unwrap();
    }
    println!("writing takes {:?}", began.elapsed() / 50);
    let began = std::time::Instant::now();
    assert_eq!(store.versions.change_requests().unwrap().len(), 20);
    println!("listing 20 change requests takes {:?}", began.elapsed());
    let began = std::time::Instant::now();
    store.versions.list_needed_bundles(&author(AUTHOR)).unwrap();
    println!("what the author's device keeps takes {:?}", began.elapsed());
    let began = std::time::Instant::now();
    for nth in 20..420 {
        let (by, asked) = (
            format!("p{nth}"),
            edited_version(&format!("p{nth}"), &[&newest]),
        );
        let ops = [
            version_op(&by, 0, &asked),
            change_request_op(&format!("r{nth}"), &by, 1, &asked),
        ];
        receive(&store, ops);
    }
    println!("400 more arriving takes {:?}", began.elapsed());
}

#[test]
fn a_request_carries_what_whoever_asks_names_it_and_says_it_does() {
    let store = store(first());
    let one = release(&store, 0, &first());
    let annas = edited_version("anna's", &[&one]);
    receive(
        &store,
        [
            version_op(ANNA, 0, &annas),
            change_request_op("r1", ANNA, 1, &annas),
        ],
    );
    let asking = |title: String, summary: String| ReceivedVersionOp {
        timestamp: 102,
        ..in_versions(
            "r2",
            ANNA,
            2,
            VersionOp::ChangeRequest {
                version: annas.hash(),
                title,
                summary,
            },
        )
    };
    let too_long_summary = asking(String::new(), "a".repeat(MAX_SUMMARY_CHARS + 1));
    let too_long_title = asking("a".repeat(MAX_TITLE_CHARS + 1), String::new());
    let longest = asking("a".repeat(MAX_TITLE_CHARS), "a".repeat(MAX_SUMMARY_CHARS));

    let requests = store.versions.change_requests().unwrap();
    assert_eq!(requests[0].title, "Title of r1");
    assert_eq!(requests[0].summary, "Summary of r1");
    assert_eq!(
        rejection_of(&store, ANNA, &too_long_summary),
        Some(VersionRejection::SummaryTooLong)
    );
    assert_eq!(
        rejection_of(&store, ANNA, &too_long_title),
        Some(VersionRejection::TitleTooLong)
    );
    assert_eq!(rejection_of(&store, ANNA, &longest), None);
}

fn withdraw_op(hash: &str, by: &str, seq: u64, change_request: &str) -> ReceivedVersionOp {
    let withdraw = VersionOp::Withdraw {
        change_request: op_hash(change_request),
    };
    in_versions(hash, by, seq, withdraw)
}

#[test]
fn only_whoever_asked_withdraws_a_request_and_accepted_wins() {
    let store = store(first());
    let one = release(&store, 0, &first());
    let annas = edited_version("anna's", &[&one]);
    let bernats = edited_version("bernat's", &[&one]);
    receive(
        &store,
        [
            version_op(ANNA, 0, &annas),
            change_request_op("r1", ANNA, 1, &annas),
            version_op("bernat", 0, &bernats),
            change_request_op("r2", "bernat", 1, &bernats),
        ],
    );
    let withdrawing =
        |by: &str, request: &str| rejection_of(&store, by, &withdraw_op("w", by, 9, request));

    assert_eq!(
        withdrawing("bernat", "r1"),
        Some(VersionRejection::NotWhoAsked)
    );
    assert_eq!(
        withdrawing(AUTHOR, "r1"),
        Some(VersionRejection::NotWhoAsked)
    );
    receive(&store, [withdraw_op("w1", ANNA, 2, "r1")]);
    assert_eq!(
        requests_in_state(&store, RequestState::Withdrawn),
        op_hashes(&["r1"])
    );
    assert_eq!(
        withdrawing(ANNA, "nothing"),
        Some(VersionRejection::AnswersNothing)
    );

    // Withdrawn as the author takes it in: accepted, whichever arrives first.
    for withdrawal_first in [true, false] {
        let store = self::store(first());
        release(&store, 0, &first());
        receive(
            &store,
            [
                version_op("bernat", 0, &bernats),
                change_request_op("r2", "bernat", 1, &bernats),
            ],
        );
        let withdrawal = withdraw_op("w2", "bernat", 2, "r2");
        let taking_in = [
            version_op(AUTHOR, 2, &bernats),
            set_main_head_op(3, &bernats),
        ];
        if withdrawal_first {
            receive(&store, [withdrawal]);
            receive(&store, taking_in);
        } else {
            receive(&store, taking_in);
            receive(&store, [withdrawal]);
        }
        assert_eq!(
            requests_in_state(&store, RequestState::Accepted),
            op_hashes(&["r2"])
        );
    }
}

#[test]
fn a_request_declined_and_withdrawn_is_declined_whichever_arrives_first() {
    for withdrawal_first in [true, false] {
        let store = store(first());
        let one = release(&store, 0, &first());
        let annas = edited_version("anna's", &[&one]);
        receive(
            &store,
            [
                version_op(ANNA, 0, &annas),
                change_request_op("r1", ANNA, 1, &annas),
            ],
        );
        let withdrawal = withdraw_op("w1", ANNA, 2, "r1");
        let decline = decline_op("d1", AUTHOR, 2, "r1");
        if withdrawal_first {
            receive(&store, [withdrawal]);
            receive(&store, [decline]);
        } else {
            receive(&store, [decline]);
            receive(&store, [withdrawal]);
        }
        assert_eq!(
            requests_in_state(&store, RequestState::Declined),
            op_hashes(&["r1"])
        );
    }
}
