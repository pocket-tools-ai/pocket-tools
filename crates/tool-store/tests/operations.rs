mod fixtures;

use std::time::Duration;

use fixtures::{
    author, list_rules, list_tool, log_id, op_hash, published, released, the_tools_author,
};
use futures::{Stream, StreamExt};
use serde_json::json;
use tool_store::{
    Database, Log, LoggedOp, NewOperations, Op, OpHash, ReceivedOp, ReceivedVersionOp, Rejection,
    StoreError, StoreEvent, ToolStore, TopicId, TopicLog, VersionOp, WrittenOp,
};

fn list_with(database: Database) -> ToolStore {
    released(ToolStore::new(list_tool(""), database).unwrap())
}

fn list() -> ToolStore {
    list_with(Database::open_in_memory().unwrap())
}

async fn next<T>(stream: &mut (impl Stream<Item = T> + Unpin)) -> T {
    tokio::time::timeout(Duration::from_secs(5), stream.next())
        .await
        .expect("the stream yields in time")
        .expect("the stream is still open")
}

fn new_operations(tool: &ToolStore) -> impl Stream<Item = NewOperations> + Unpin {
    let events = tool.events();
    Box::pin(futures::stream::unfold(events, |mut events| async move {
        loop {
            if let StoreEvent::LogGrew(new) = events.recv().await.ok()? {
                return Some((new, events));
            }
        }
    }))
}

fn grown(topic: &TopicId, by: &str, length: u64) -> NewOperations {
    NewOperations {
        topic_id: *topic,
        log_id: log_id(by),
        author: author(by),
        length,
    }
}

fn marta_adds(tool: &ToolStore, topic: &TopicId, seq: u64, text: &str) {
    let before = format!("marta-{}", seq.saturating_sub(1));
    let deps: &[&str] = if seq == 0 { &[] } else { &[&before] };
    let op = published("marta", seq, "add-item", json!({ "text": text }), deps);
    tool.receive(topic, &op).unwrap();
}

fn texts_at(ops: &[LoggedOp]) -> Vec<(u64, &str)> {
    ops.iter()
        .map(|logged| {
            (
                logged.position,
                logged.op.written.payload["text"].as_str().unwrap(),
            )
        })
        .collect()
}

fn hashes(logs: Vec<Log>) -> Vec<OpHash> {
    logs.into_iter()
        .flat_map(|log| log.ops)
        .map(|op| op.hash)
        .collect()
}

async fn stays_quiet<T>(stream: &mut (impl Stream<Item = T> + Unpin)) -> bool {
    tokio::time::timeout(Duration::from_millis(100), stream.next())
        .await
        .is_err()
}

#[tokio::test]
async fn each_topic_is_listed_once_in_the_order_it_was_opened() {
    let tool = list();
    assert_eq!(tool.topics.subscribed().unwrap(), Vec::new());

    let shared = tool.topics.topic("items", "").unwrap();
    let second = tool.topics.topic("items", "weekend").unwrap();
    tool.topics.topic("items", "").unwrap();
    assert_eq!(tool.topics.subscribed().unwrap(), vec![shared, second]);
}

#[tokio::test]
async fn a_tool_never_writes_a_group_change() {
    let tool = list();
    let secrets = tool
        .topics
        .space("secrets", TopicId::from(blake3::hash(b"a space")))
        .unwrap()
        .id;

    let forged = tool.draft(
        &secrets,
        &author("me"),
        "add-member",
        json!({ "member": author("me") }),
        Vec::new(),
    );
    assert!(matches!(
        forged,
        Err(StoreError::Rejected(Rejection::Rules(
            tool::Rejection::GroupOp(_)
        )))
    ));

    // Nor is one somebody else wrote taken in, whatever it says.
    let joan = json!({ "member": author("joan") });
    let theirs = published("joan", 0, "add-member", joan, &[]);
    tool.receive(&secrets, &theirs).unwrap();
    assert!(tool.logs.whole_logs(&secrets).unwrap().is_empty());
}

#[tokio::test]
async fn a_topic_must_be_of_one_of_the_tools_types() {
    let refused = list().topics.topic("songs", "");
    assert!(matches!(refused, Err(StoreError::UnknownTopicType(_))));
}

#[tokio::test]
async fn a_log_is_read_by_position() {
    let tool = list();
    let topic = tool.topics.topic("items", "").unwrap().id;
    assert_eq!(tool.logs.all_logs_for_topic(&topic).unwrap(), Vec::new());
    for (seq, text) in ["pomes", "pa", "oli"].into_iter().enumerate() {
        marta_adds(&tool, &topic, seq as u64, text);
    }

    let logs = tool.logs.all_logs_for_topic(&topic).unwrap();
    assert_eq!(logs, vec![TopicLog::of_author(author("marta"), 3)]);
    let log = &logs[0].log_id;
    let read = |start, end| tool.logs.get_log(&topic, log, start, end).unwrap();
    assert_eq!(texts_at(&read(0, 3)), [(0, "pomes"), (1, "pa"), (2, "oli")]);
    assert_eq!(texts_at(&read(1, 2)), [(1, "pa")]);
    assert_eq!(texts_at(&read(2, 100)), [(2, "oli")]);
    assert_eq!(read(3, 3), Vec::new());
    assert_eq!(read(0, 3)[0].log_id, *log);
}

#[tokio::test]
async fn a_log_is_read_by_timestamp_with_either_side_open() {
    let tool = list();
    let topic = tool.topics.topic("items", "").unwrap().id;
    // The fixture stamps each operation with its sequence number.
    for (seq, text) in ["pomes", "pa", "oli"].into_iter().enumerate() {
        marta_adds(&tool, &topic, seq as u64, text);
    }

    let read = |start, end| {
        tool.logs
            .get_log_by_timestamp(&topic, &log_id("marta"), start, end)
            .unwrap()
    };
    assert_eq!(texts_at(&read(Some(1), Some(2))), [(1, "pa")]);
    assert_eq!(texts_at(&read(Some(1), None)), [(1, "pa"), (2, "oli")]);
    assert_eq!(texts_at(&read(None, Some(2))), [(0, "pomes"), (1, "pa")]);
    assert_eq!(read(None, None).len(), 3);
}

#[tokio::test]
async fn a_log_that_gets_new_operations_is_told_with_its_length() {
    let tool = list();
    let topic = tool.topics.topic("items", "").unwrap().id;
    marta_adds(&tool, &topic, 0, "pomes");

    // What was there before is read, not told.
    let mut told = new_operations(&tool);
    assert!(stays_quiet(&mut told).await);

    marta_adds(&tool, &topic, 1, "pa");
    assert_eq!(next(&mut told).await, grown(&topic, "marta", 2));

    let other_topic = tool.topics.topic("items", "other").unwrap().id;
    tool.receive(
        &other_topic,
        &published("joan", 0, "add-item", json!({ "text": "pa" }), &[]),
    )
    .unwrap();
    assert_eq!(next(&mut told).await, grown(&other_topic, "joan", 1));
    assert!(stays_quiet(&mut told).await);
}

#[tokio::test]
async fn what_the_rules_refuse_never_shows() {
    let tool = list();
    let topic = tool.topics.topic("items", "").unwrap().id;
    tool.receive(
        &topic,
        &published("marta", 0, "add-item", json!({ "text": 3 }), &[]),
    )
    .unwrap();
    tool.receive(
        &topic,
        &published("joan", 0, "add-item", json!({ "text": "  " }), &[]),
    )
    .unwrap();

    assert_eq!(tool.logs.whole_logs(&topic).unwrap(), Vec::new());
}

#[tokio::test]
async fn validate_can_look_at_what_an_operation_refers_to() {
    let tool = list();
    let topic = tool.topics.topic("items", "").unwrap().id;
    tool.receive(
        &topic,
        &published("marta", 0, "add-item", json!({ "text": "pomes" }), &[]),
    )
    .unwrap();
    tool.receive(
        &topic,
        &published(
            "joan",
            0,
            "remove-item",
            json!({ "item": op_hash("marta-0") }),
            &["marta-0"],
        ),
    )
    .unwrap();
    tool.receive(
        &topic,
        &published(
            "anna",
            0,
            "remove-item",
            json!({ "item": op_hash("never-existed") }),
            &[],
        ),
    )
    .unwrap();

    let authors: Vec<_> = tool
        .logs
        .whole_logs(&topic)
        .unwrap()
        .into_iter()
        .map(|log| log.author)
        .collect();
    assert_eq!(authors, [author("marta"), author("joan")]);
}

#[tokio::test]
async fn validate_does_not_see_the_operations_of_another_topic() {
    let tool = list();
    let weekly = tool.topics.topic("items", "weekly").unwrap().id;
    let party = tool.topics.topic("items", "party").unwrap().id;
    tool.receive(
        &weekly,
        &published("marta", 0, "add-item", json!({ "text": "pomes" }), &[]),
    )
    .unwrap();
    tool.receive(
        &party,
        &published(
            "joan",
            0,
            "remove-item",
            json!({ "item": op_hash("marta-0") }),
            &["marta-0"],
        ),
    )
    .unwrap();

    assert_eq!(tool.logs.whole_logs(&party).unwrap(), Vec::new());
}

#[tokio::test]
async fn data_survives_reopening_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let database = dir.path().join("node.db");
    let open = || Database::open(&database).map(list_with);

    let topic = open().unwrap().topics.topic("items", "").unwrap();

    assert_eq!(open().unwrap().topics.subscribed().unwrap(), vec![topic]);
}

/// What Joan published at `seq`, called `hash`, on top of those called
/// `deps`.
fn from_peer(hash: &str, seq: u64, text: &str, deps: &[&str]) -> ReceivedOp {
    ReceivedOp {
        seq,
        deps: deps.iter().map(|dep| op_hash(dep)).collect(),
        op: Op {
            hash: op_hash(hash),
            timestamp: seq,
            written: WrittenOp {
                author: author("joan"),
                op_type: "add-item".to_string(),
                payload: json!({ "text": text }),
                blobs: Vec::new(),
                rules: list_rules(),
            },
        },
    }
}

#[tokio::test]
async fn ops_from_a_peer_that_arrive_out_of_order_are_held_until_they_fit() {
    let tool = list();
    let topic = tool.topics.topic("items", "").unwrap().id;
    let mut told = new_operations(&tool);

    tool.receive(&topic, &from_peer("j1", 1, "pa", &["j0"]))
        .unwrap();
    assert!(stays_quiet(&mut told).await);

    tool.receive(&topic, &from_peer("j0", 0, "pomes", &[]))
        .unwrap();
    assert_eq!(next(&mut told).await, grown(&topic, "joan", 2));
    assert_eq!(
        hashes(tool.logs.whole_logs(&topic).unwrap()),
        [op_hash("j0"), op_hash("j1")]
    );
}

#[tokio::test]
async fn a_peers_invalid_op_stops_the_rest_of_their_log() {
    let tool = list();
    let topic = tool.topics.topic("items", "").unwrap().id;

    tool.receive(&topic, &from_peer("j0", 0, "pomes", &[]))
        .unwrap();
    tool.receive(&topic, &from_peer("j1", 1, "   ", &["j0"]))
        .unwrap();
    tool.receive(&topic, &from_peer("j2", 2, "oli", &["j1"]))
        .unwrap();

    assert_eq!(
        hashes(tool.logs.whole_logs(&topic).unwrap()),
        [op_hash("j0")]
    );
}

#[tokio::test]
async fn the_same_type_and_key_give_the_same_topic_on_every_device() {
    let martas = list();
    let joans = list();
    let on_martas = martas.topics.topic("items", "").unwrap();
    let on_joans = joans.topics.topic("items", "").unwrap();
    assert_eq!(on_martas, on_joans);

    let keyed = martas.topics.topic("items", "weekend").unwrap();
    assert_ne!(keyed.id, on_martas.id);
}

#[tokio::test]
async fn nothing_is_taken_in_for_a_topic_this_device_has_not_worked_out() {
    let tool = list();
    let unsubscribed = tool_store::TopicId::from(blake3::hash(b"someone else's topic"));

    let received = tool.receive(&unsubscribed, &from_peer("j0", 0, "pomes", &[]));
    assert!(matches!(received, Err(StoreError::UnknownTopic(_))));

    let prepared = tool.draft(
        &unsubscribed,
        &author("me"),
        "add-item",
        json!({ "text": "pa" }),
        Vec::new(),
    );
    assert!(matches!(prepared, Err(StoreError::UnknownTopic(_))));
}

#[tokio::test]
async fn a_draft_builds_on_the_valid_operations_nothing_valid_builds_on() {
    let tool = list();
    let topic = tool.topics.topic("items", "").unwrap().id;
    let adds = |by: &str, seq: u64, text: &str, deps: &[&str]| {
        let op = published(by, seq, "add-item", json!({ "text": text }), deps);
        tool.receive(&topic, &op).unwrap();
    };
    let heads = || {
        let payload = json!({ "text": "pa" });
        tool.draft(&topic, &author("me"), "add-item", payload, Vec::new())
            .unwrap()
            .deps
    };
    let ops = |names: &[&str]| -> Vec<OpHash> { names.iter().map(|name| op_hash(name)).collect() };
    assert_eq!(heads(), Vec::new());

    adds("marta", 0, "pomes", &[]);
    adds("joan", 0, "pa", &[]);
    assert_eq!(heads(), ops(&["marta-0", "joan-0"]));

    adds("anna", 0, "oli", &["marta-0"]);
    assert_eq!(heads(), ops(&["joan-0", "anna-0"]));

    // One that waits takes nothing from the heads until it is valid.
    adds("pau", 1, "sal", &["joan-0"]);
    assert_eq!(heads(), ops(&["joan-0", "anna-0"]));
    adds("pau", 0, "ous", &["anna-0"]);
    assert_eq!(heads(), ops(&["pau-1", "pau-0"]));

    // Nor does one the rules refuse.
    adds("berta", 0, " ", &["pau-0"]);
    assert_eq!(heads(), ops(&["pau-1", "pau-0"]));
}

#[tokio::test]
async fn a_draft_is_signed_as_the_rules_saw_it() {
    let tool = list();
    let topic = tool.topics.topic("items", "").unwrap().id;
    marta_adds(&tool, &topic, 0, "pomes");

    let blob = tool::BlobHash::of(b"a picture");
    let draft = tool
        .draft(
            &topic,
            &author("joan"),
            "add-item",
            json!({ "text": "pa" }),
            vec![blob],
        )
        .unwrap();
    assert_eq!(draft.deps, [op_hash("marta-0")]);
    assert_eq!(
        draft.written,
        WrittenOp {
            author: author("joan"),
            op_type: "add-item".to_string(),
            payload: json!({ "text": "pa" }),
            blobs: vec![blob],
            rules: list_rules(),
        }
    );

    let signed = draft.clone().signed(op_hash("joan-0"), 0, 1234);
    tool.receive(&topic, &signed).unwrap();
    let read = tool
        .logs
        .get_log(&topic, &log_id("joan"), 0, 1)
        .unwrap()
        .remove(0)
        .op;
    assert_eq!(read.hash, op_hash("joan-0"));
    assert_eq!(read.timestamp, 1234);
    assert_eq!(read.written, draft.written);
    assert_eq!(tool.logs.builds_on(&read.hash).unwrap(), draft.deps);
}

#[tokio::test]
async fn everyone_who_wrote_in_the_tool_is_one_of_its_authors() {
    let unreleased = ToolStore::new(list_tool(""), Database::open_in_memory().unwrap()).unwrap();
    assert_eq!(unreleased.every_author().unwrap(), [the_tools_author()]);

    let tool = released(unreleased);
    let change_request = ReceivedVersionOp {
        hash: op_hash("request-1"),
        author: author("pau"),
        seq: 0,
        timestamp: 1,
        op: VersionOp::ChangeRequest {
            bundle: tool.tool().bundle().hash(),
            rules: list_rules(),
            based_on: op_hash("version-1"),
        },
    };
    tool.receive_version(&change_request).unwrap();
    let topic = tool.topics.topic("items", "").unwrap().id;
    let adds = |by: &str, text: &str| {
        let op = published(by, 0, "add-item", json!({ "text": text }), &[]);
        tool.receive(&topic, &op).unwrap();
    };
    adds("joan", "pomes");
    // Refused by the rules.
    adds("nobody", " ");
    // The tool's author writes in its own topics too, and is there once.
    adds("the tool's author", "pa");

    assert_eq!(
        tool.every_author().unwrap(),
        [the_tools_author(), author("pau"), author("joan")]
    );
}
