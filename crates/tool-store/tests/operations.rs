mod fixtures;

use std::time::Duration;

use fixtures::{
    Log, author, first_version, list_rules, list_tool, log_id, op_hash, published, released,
    the_tools_author, whole_logs,
};
use futures::{Stream, StreamExt};
use serde_json::json;
use tool::{
    Op, OpHash, TopicId, WrittenOp,
    api::{GrownLog, LoggedOp, TopicLog},
};
use tool_store::{
    Database, ReceivedOp, ReceivedVersionOp, StoreError, StoreEvent, ToolStore, Version, VersionOp,
    WriteRejection,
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

fn new_operations(tool: &ToolStore) -> impl Stream<Item = GrownLog> + Unpin {
    let events = tool.events();
    Box::pin(futures::stream::unfold(events, |mut events| async move {
        loop {
            if let StoreEvent::LogGrew(new) = events.recv().await.ok()? {
                return Some((new, events));
            }
        }
    }))
}

fn grown(topic: &TopicId, by: &str, length: u64) -> GrownLog {
    GrownLog {
        topic_id: *topic,
        log: TopicLog::of_author(author(by), length),
    }
}

fn marta_adds(tool: &ToolStore, topic: &TopicId, seq: u64, text: &str) {
    let op = published("marta", seq, "add-item", json!({ "text": text }));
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

    let shared = tool.topics.subscribe_to_public_topic("items", "").unwrap();
    let second = tool
        .topics
        .subscribe_to_public_topic("items", "weekend")
        .unwrap();
    tool.topics.subscribe_to_public_topic("items", "").unwrap();
    assert_eq!(tool.topics.subscribed().unwrap(), vec![shared, second]);
}

#[tokio::test]
async fn a_tool_never_writes_a_group_change() {
    let tool = list();
    let secrets = tool
        .topics
        .subscribe_to_private_topic("secrets", TopicId::from(blake3::hash(b"a space")))
        .unwrap()
        .id();

    let forged = tool.validate_op_to_write(
        &secrets,
        &author("me"),
        "add-member",
        json!({ "member": author("me") }),
        Vec::new(),
    );
    assert!(matches!(
        forged,
        Err(StoreError::Rejected(WriteRejection::Rules(
            tool::RulesRejection::GroupOp(_)
        )))
    ));

    // Nor is one somebody else wrote taken in, whatever it says.
    let joan = json!({ "member": author("joan") });
    let theirs = published("joan", 0, "add-member", joan);
    tool.receive(&secrets, &theirs).unwrap();
    assert!(whole_logs(&tool, &secrets).is_empty());
}

#[tokio::test]
async fn a_topic_must_be_of_one_of_the_tools_types() {
    let refused = list().topics.subscribe_to_public_topic("songs", "");
    assert!(matches!(refused, Err(StoreError::UnknownTopicType(_))));
}

#[tokio::test]
async fn a_log_is_read_by_position() {
    let tool = list();
    let topic = tool
        .topics
        .subscribe_to_public_topic("items", "")
        .unwrap()
        .id();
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
    let topic = tool
        .topics
        .subscribe_to_public_topic("items", "")
        .unwrap()
        .id();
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
    let topic = tool
        .topics
        .subscribe_to_public_topic("items", "")
        .unwrap()
        .id();
    marta_adds(&tool, &topic, 0, "pomes");

    // What was there before is read, not told.
    let mut told = new_operations(&tool);
    assert!(stays_quiet(&mut told).await);

    marta_adds(&tool, &topic, 1, "pa");
    assert_eq!(next(&mut told).await, grown(&topic, "marta", 2));

    let other_topic = tool
        .topics
        .subscribe_to_public_topic("items", "other")
        .unwrap()
        .id();
    tool.receive(
        &other_topic,
        &published("joan", 0, "add-item", json!({ "text": "pa" })),
    )
    .unwrap();
    assert_eq!(next(&mut told).await, grown(&other_topic, "joan", 1));
    assert!(stays_quiet(&mut told).await);
}

#[tokio::test]
async fn what_the_rules_refuse_never_shows() {
    let tool = list();
    let topic = tool
        .topics
        .subscribe_to_public_topic("items", "")
        .unwrap()
        .id();
    tool.receive(
        &topic,
        &published("marta", 0, "add-item", json!({ "text": 3 })),
    )
    .unwrap();
    tool.receive(
        &topic,
        &published("joan", 0, "add-item", json!({ "text": "  " })),
    )
    .unwrap();

    assert_eq!(whole_logs(&tool, &topic), Vec::new());
}

#[tokio::test]
async fn validate_can_look_at_what_an_operation_refers_to() {
    let tool = list();
    let topic = tool
        .topics
        .subscribe_to_public_topic("items", "")
        .unwrap()
        .id();
    tool.receive(
        &topic,
        &published("marta", 0, "add-item", json!({ "text": "pomes" })),
    )
    .unwrap();
    tool.receive(
        &topic,
        &published(
            "joan",
            0,
            "remove-item",
            json!({ "item": op_hash("marta-0") }),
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
        ),
    )
    .unwrap();

    let authors: Vec<_> = whole_logs(&tool, &topic)
        .into_iter()
        .map(|log| log.author)
        .collect();
    assert_eq!(authors, [author("marta"), author("joan")]);
}

#[tokio::test]
async fn validate_does_not_see_the_operations_of_another_topic() {
    let tool = list();
    let weekly = tool
        .topics
        .subscribe_to_public_topic("items", "weekly")
        .unwrap()
        .id();
    let party = tool
        .topics
        .subscribe_to_public_topic("items", "party")
        .unwrap()
        .id();
    tool.receive(
        &weekly,
        &published("marta", 0, "add-item", json!({ "text": "pomes" })),
    )
    .unwrap();
    tool.receive(
        &party,
        &published(
            "joan",
            0,
            "remove-item",
            json!({ "item": op_hash("marta-0") }),
        ),
    )
    .unwrap();

    assert_eq!(whole_logs(&tool, &party), Vec::new());
}

#[tokio::test]
async fn data_survives_reopening_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let database = dir.path().join("node.db");
    let open = || Database::open(&database).map(list_with);

    let topic = open()
        .unwrap()
        .topics
        .subscribe_to_public_topic("items", "")
        .unwrap();

    assert_eq!(open().unwrap().topics.subscribed().unwrap(), vec![topic]);
}

/// What Joan published at `seq`, called `hash`.
fn from_peer(hash: &str, seq: u64, text: &str) -> ReceivedOp {
    ReceivedOp {
        seq,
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
    let topic = tool
        .topics
        .subscribe_to_public_topic("items", "")
        .unwrap()
        .id();
    let mut told = new_operations(&tool);

    tool.receive(&topic, &from_peer("j1", 1, "pa")).unwrap();
    assert!(stays_quiet(&mut told).await);

    tool.receive(&topic, &from_peer("j0", 0, "pomes")).unwrap();
    assert_eq!(next(&mut told).await, grown(&topic, "joan", 2));
    assert_eq!(
        hashes(whole_logs(&tool, &topic)),
        [op_hash("j0"), op_hash("j1")]
    );
}

#[tokio::test]
async fn a_peers_invalid_op_stops_the_rest_of_their_log() {
    let tool = list();
    let topic = tool
        .topics
        .subscribe_to_public_topic("items", "")
        .unwrap()
        .id();

    tool.receive(&topic, &from_peer("j0", 0, "pomes")).unwrap();
    tool.receive(&topic, &from_peer("j1", 1, "   ")).unwrap();
    tool.receive(&topic, &from_peer("j2", 2, "oli")).unwrap();

    assert_eq!(hashes(whole_logs(&tool, &topic)), [op_hash("j0")]);
}

#[tokio::test]
async fn the_same_type_and_key_give_the_same_topic_on_every_device() {
    let martas = list();
    let joans = list();
    let on_martas = martas
        .topics
        .subscribe_to_public_topic("items", "")
        .unwrap();
    let on_joans = joans.topics.subscribe_to_public_topic("items", "").unwrap();
    assert_eq!(on_martas, on_joans);

    let keyed = martas
        .topics
        .subscribe_to_public_topic("items", "weekend")
        .unwrap();
    assert_ne!(keyed.id(), on_martas.id());
}

#[tokio::test]
async fn nothing_is_taken_in_for_a_topic_this_device_has_not_worked_out() {
    let tool = list();
    let unsubscribed = TopicId::from(blake3::hash(b"someone else's topic"));

    let received = tool.receive(&unsubscribed, &from_peer("j0", 0, "pomes"));
    assert!(matches!(received, Err(StoreError::UnknownTopic(_))));

    let prepared = tool.validate_op_to_write(
        &unsubscribed,
        &author("me"),
        "add-item",
        json!({ "text": "pa" }),
        Vec::new(),
    );
    assert!(matches!(prepared, Err(StoreError::UnknownTopic(_))));
}

#[tokio::test]
async fn a_draft_is_signed_as_the_rules_saw_it() {
    let tool = list();
    let topic = tool
        .topics
        .subscribe_to_public_topic("items", "")
        .unwrap()
        .id();
    marta_adds(&tool, &topic, 0, "pomes");

    let blob = tool::BlobHash::of(b"a picture");
    let draft = tool
        .validate_op_to_write(
            &topic,
            &author("joan"),
            "add-item",
            json!({ "text": "pa" }),
            vec![blob],
        )
        .unwrap();
    assert_eq!(
        draft,
        WrittenOp {
            author: author("joan"),
            op_type: "add-item".to_string(),
            payload: json!({ "text": "pa" }),
            blobs: vec![blob],
            rules: list_rules(),
        }
    );

    let signed = ReceivedOp {
        seq: 0,
        op: Op {
            hash: op_hash("joan-0"),
            timestamp: 1234,
            written: draft.clone(),
        },
    };
    tool.receive(&topic, &signed).unwrap();
    let read = tool
        .logs
        .get_log(&topic, &log_id("joan"), 0, 1)
        .unwrap()
        .remove(0)
        .op;
    assert_eq!(read.hash, op_hash("joan-0"));
    assert_eq!(read.timestamp, 1234);
    assert_eq!(read.written, draft);
}

#[tokio::test]
async fn everyone_who_wrote_in_the_tool_is_one_of_its_authors() {
    let unreleased = ToolStore::new(list_tool(""), Database::open_in_memory().unwrap()).unwrap();
    assert_eq!(unreleased.every_author().unwrap(), [the_tools_author()]);

    let tool = released(unreleased);
    let version = Version {
        parents: vec![first_version(tool.tool()).hash()],
        ..first_version(tool.tool())
    };
    let request = VersionOp::ChangeRequest {
        version: version.hash(),
    };
    for (seq, op) in [(0, VersionOp::Version(version)), (1, request)] {
        let received = ReceivedVersionOp {
            hash: op_hash(&format!("request-{seq}")),
            author: author("pau"),
            seq,
            timestamp: 1,
            op,
        };
        tool.receive_version(&received).unwrap();
    }
    let topic = tool
        .topics
        .subscribe_to_public_topic("items", "")
        .unwrap()
        .id();
    let adds = |by: &str, text: &str| {
        let op = published(by, 0, "add-item", json!({ "text": text }));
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

#[test]
fn a_notification_reads_what_its_operation_names() {
    let tool = list();
    let items = tool
        .topics
        .subscribe_to_public_topic("items", "")
        .unwrap()
        .id();
    marta_adds(&tool, &items, 0, "pomes");
    let removed = published(
        "marta",
        1,
        "remove-item",
        json!({ "item": op_hash("marta-0") }),
    );
    tool.receive(&items, &removed).unwrap();
    let shown = tool
        .notification(&items, &removed.op, &author("joan"))
        .unwrap()
        .unwrap()
        .expect("the notification says something of it");
    assert_eq!(shown.body, "Fora: pomes");
    assert_eq!(shown.route.as_deref(), Some("/"));
    // An operation type without a notification says nothing.
    let added = published("marta", 0, "add-item", json!({ "text": "pomes" }));
    let silent = tool.notification(&items, &added.op, &author("joan"));
    assert_eq!(silent.unwrap().unwrap(), None);
}
