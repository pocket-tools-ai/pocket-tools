//! What a network accepts as carried over from an older version's network,
//! and how a network is read for a migration.

use std::{collections::BTreeMap, sync::Arc};

use serde_json::json;
use tool::{MigratedOp, MigrationInput, Op, Origin, Tool, ToolBundle, TopicRef};
use tool_node::{
    Database, MigrationCheck, MigrationGate, NodeError, Rejection, SnapshotRead, SnapshotTopic,
    ToolStore,
};

const OWNER: &str = "0000000000000000000000000000000000000000000000000000000000000001";
const ANNA: &str = "0000000000000000000000000000000000000000000000000000000000000002";
const PERE: &str = "0000000000000000000000000000000000000000000000000000000000000003";

/// Notes signed by whoever they say wrote them, and pins of existing notes.
fn notes_tool() -> Tool {
    let files: BTreeMap<String, Vec<u8>> = [
        ("manifest.json", r#"{ "name": "Notes", "icon": "icon.svg" }"#),
        ("icon.svg", "<svg/>"),
        ("topics/notes/topic.json", r#"{ "private": false }"#),
        (
            "topics/notes/ops/note/schema.json",
            r#"{ "type": "object", "required": ["text", "by"] }"#,
        ),
        (
            "topics/notes/ops/note/validate.js",
            "export function validate(op) { return op.payload.by === op.author; }",
        ),
        ("topics/notes/ops/pin/schema.json", r#"{ "type": "object", "required": ["note"] }"#),
        (
            "topics/notes/ops/pin/validate.js",
            "export function validate(op, ctx) { const note = ctx.get(op.payload.note); return note !== null && note.type === 'note'; }",
        ),
    ]
    .into_iter()
    .map(|(path, contents)| (path.to_string(), contents.as_bytes().to_vec()))
    .collect();
    ToolBundle::new(files)
        .unwrap()
        .compile()
        .unwrap()
        .for_tool_key("owner.nonce")
}

fn store(gate: MigrationGate) -> ToolStore {
    ToolStore::with_migration(
        Arc::new(notes_tool()),
        Database::open_in_memory().unwrap(),
        gate,
    )
    .unwrap()
}

fn note(hash: &str, author: &str, text: &str, deps: &[&str], origin: Option<Origin>) -> Op {
    Op {
        hash: hash.to_string(),
        author: author.to_string(),
        timestamp: 0,
        op_type: "note".to_string(),
        payload: json!({ "text": text, "by": origin.as_ref().map_or(author, |o| o.author.as_str()) }),
        deps: deps.iter().map(|dep| dep.to_string()).collect(),
        origin,
    }
}

fn notes_topic() -> TopicRef {
    TopicRef {
        topic_type: "notes".to_string(),
        key: String::new(),
    }
}

fn migrated(text: &str, from: &Origin) -> MigratedOp {
    MigratedOp {
        topic: notes_topic(),
        op_type: "note".to_string(),
        payload: json!({ "text": text, "by": from.author }),
        origin: from.clone(),
    }
}

fn origin(author: &str, hash: &str) -> Origin {
    Origin {
        author: author.to_string(),
        hash: hash.to_string(),
    }
}

fn status(store: &ToolStore, topic: &tool::TopicId, author: &str) -> usize {
    store
        .logs(topic)
        .unwrap()
        .into_iter()
        .find(|log| log.author == author)
        .map_or(0, |log| log.ops.len())
}

#[test]
fn only_what_the_migration_made_is_accepted_as_carried_over() {
    let from_anna = origin(ANNA, "a1");
    let tool = notes_tool();
    let check = MigrationCheck::new(OWNER, &tool, &[migrated("hola", &from_anna)]).unwrap();
    let store = store(MigrationGate::from(check));
    let topic = store.topic("notes", "").unwrap();

    // Signed by the owner, made by the migration, judged as Anna's.
    store
        .receive(
            &topic.id,
            0,
            &note("m1", OWNER, "hola", &[], Some(from_anna.clone())),
        )
        .unwrap();
    assert_eq!(status(&store, &topic.id, OWNER), 1);

    // Someone else carrying the same over.
    store
        .receive(
            &topic.id,
            0,
            &note("p1", PERE, "hola", &[], Some(from_anna.clone())),
        )
        .unwrap();
    // The owner putting words in Anna's mouth.
    store
        .receive(
            &topic.id,
            1,
            &note("m2", OWNER, "adeu", &["m1"], Some(from_anna)),
        )
        .unwrap();
    assert_eq!(status(&store, &topic.id, PERE), 0);
    assert_eq!(status(&store, &topic.id, OWNER), 1);
}

#[test]
fn without_a_migration_nothing_is_carried_over() {
    let store = store(MigrationGate::default());
    let topic = store.topic("notes", "").unwrap();
    store
        .receive(
            &topic.id,
            0,
            &note("m1", OWNER, "hola", &[], Some(origin(ANNA, "a1"))),
        )
        .unwrap();
    assert_eq!(status(&store, &topic.id, OWNER), 0);
    // And nothing is signed that would be.
    let refused = store.prepare(
        &topic.id,
        OWNER,
        "note",
        &json!({ "text": "hola", "by": ANNA }),
        Some(&origin(ANNA, "a1")),
    );
    assert!(matches!(
        refused,
        Err(NodeError::Rejected(Rejection::Origin(_)))
    ));
}

#[test]
fn what_points_at_an_old_operation_finds_what_it_was_carried_over_to() {
    let from_anna = origin(ANNA, "old-note");
    let tool = notes_tool();
    let check = MigrationCheck::new(OWNER, &tool, &[migrated("hola", &from_anna)]).unwrap();
    let store = store(MigrationGate::from(check));
    let topic = store.topic("notes", "").unwrap();
    store
        .receive(
            &topic.id,
            0,
            &note("m1", OWNER, "hola", &[], Some(from_anna)),
        )
        .unwrap();
    let deps = store
        .prepare(&topic.id, PERE, "pin", &json!({ "note": "old-note" }), None)
        .unwrap();
    assert_eq!(deps, vec!["m1".to_string()]);
}

#[test]
fn a_migration_is_tried_in_full_before_anything_is_published() {
    let tool = Arc::new(notes_tool());
    let fine = migrated("hola", &origin(ANNA, "a1"));
    let check = ToolStore::try_migration(tool.clone(), OWNER, std::slice::from_ref(&fine)).unwrap();
    assert_eq!(check.expected.len(), 1);
    // A pin of a note that was never carried over.
    let dangling = MigratedOp {
        topic: notes_topic(),
        op_type: "pin".to_string(),
        payload: json!({ "note": "nowhere" }),
        origin: origin(PERE, "p1"),
    };
    assert!(ToolStore::try_migration(tool, OWNER, &[fine, dangling]).is_err());
}

/// Anna writes a1, Pere writes p1 on it, then Anna a2 and Pere p2 side by
/// side: the heads are a2 and p2.
fn written(store: &ToolStore, order: &[&str]) -> tool::TopicId {
    let topic = store.topic("notes", "").unwrap();
    let ops = BTreeMap::from([
        ("a1", (0, note("a1", ANNA, "a1", &[], None))),
        ("p1", (0, note("p1", PERE, "p1", &["a1"], None))),
        ("a2", (1, note("a2", ANNA, "a2", &["p1"], None))),
        ("p2", (1, note("p2", PERE, "p2", &["p1"], None))),
    ]);
    for hash in order {
        let (seq, op) = &ops[hash];
        store.receive(&topic.id, *seq, op).unwrap();
    }
    topic.id
}

fn read(store: &ToolStore, snapshot: &[SnapshotTopic]) -> Vec<String> {
    match store.snapshot_ops(snapshot).unwrap() {
        SnapshotRead::Ops(inputs) => inputs
            .into_iter()
            .map(|MigrationInput { op, .. }| op.hash)
            .collect(),
        SnapshotRead::Missing(missing) => panic!("missing {missing:?}"),
    }
}

#[test]
fn every_peer_reads_a_snapshot_in_the_same_order() {
    let one = store(MigrationGate::default());
    let other = store(MigrationGate::default());
    written(&one, &["a1", "p1", "a2", "p2"]);
    written(&other, &["p2", "a2", "p1", "a1"]);
    let snapshot = one.snapshot().unwrap();
    let mut heads = snapshot[0].heads.clone();
    heads.sort();
    let mut other_heads = other.snapshot().unwrap()[0].heads.clone();
    other_heads.sort();
    assert_eq!(heads, other_heads);
    assert_eq!(read(&one, &snapshot), vec!["a1", "p1", "a2", "p2"]);
    assert_eq!(read(&other, &snapshot), read(&one, &snapshot));
}

#[test]
fn a_snapshot_waits_for_what_it_reaches_and_tells_apart_what_came_after() {
    let one = store(MigrationGate::default());
    let topic = written(&one, &["a1", "p1"]);
    let at_p1 = one.snapshot().unwrap();
    let other = store(MigrationGate::default());
    written(&other, &["a1"]);
    assert!(matches!(
        other.snapshot_ops(&at_p1).unwrap(),
        SnapshotRead::Missing(_)
    ));

    // Written after the snapshot: outside it.
    one.receive(&topic, 1, &note("a2", ANNA, "a2", &["p1"], None))
        .unwrap();
    let outside: Vec<String> = one
        .outside_snapshot(&at_p1, ANNA)
        .unwrap()
        .into_iter()
        .map(|(_, op)| op.hash)
        .collect();
    assert_eq!(outside, vec!["a2"]);
    assert!(one.outside_snapshot(&at_p1, PERE).unwrap().is_empty());
}

#[test]
fn a_snapshot_can_not_name_operations_of_another_topic() {
    let one = store(MigrationGate::default());
    written(&one, &["a1"]);
    one.topic("notes", "elsewhere").unwrap();
    let smuggled = vec![SnapshotTopic {
        topic: TopicRef {
            topic_type: "notes".to_string(),
            key: "elsewhere".to_string(),
        },
        heads: vec!["a1".to_string()],
    }];
    assert!(matches!(
        one.snapshot_ops(&smuggled).unwrap(),
        SnapshotRead::Missing(_)
    ));
    let twice = vec![
        SnapshotTopic {
            topic: notes_topic(),
            heads: vec!["a1".to_string()],
        },
        SnapshotTopic {
            topic: notes_topic(),
            heads: vec!["a1".to_string()],
        },
    ];
    assert!(matches!(
        one.snapshot_ops(&twice),
        Err(NodeError::BadSnapshot)
    ));
}

#[test]
fn each_carried_over_operation_is_accepted_as_often_as_the_migration_makes_it() {
    let from_anna = origin(ANNA, "a1");
    let tool = notes_tool();
    let check = MigrationCheck::new(OWNER, &tool, &[migrated("hola", &from_anna)]).unwrap();
    let store = store(MigrationGate::from(check));
    let topic = store.topic("notes", "").unwrap();
    store
        .receive(
            &topic.id,
            0,
            &note("m1", OWNER, "hola", &[], Some(from_anna.clone())),
        )
        .unwrap();
    // The same again, replayed by the owner.
    store
        .receive(
            &topic.id,
            1,
            &note("m2", OWNER, "hola", &["m1"], Some(from_anna.clone())),
        )
        .unwrap();
    assert_eq!(status(&store, &topic.id, OWNER), 1);
    let replay = store.prepare(
        &topic.id,
        OWNER,
        "note",
        &json!({ "text": "hola", "by": ANNA }),
        Some(&from_anna),
    );
    assert!(matches!(
        replay,
        Err(NodeError::Rejected(Rejection::Origin(_)))
    ));
}

#[test]
fn what_is_carried_over_builds_only_on_what_the_owner_carried_over() {
    let from_anna = origin(ANNA, "a1");
    let from_pere = origin(PERE, "p1");
    let tool = notes_tool();
    let check = MigrationCheck::new(
        OWNER,
        &tool,
        &[migrated("hola", &from_anna), migrated("adeu", &from_pere)],
    )
    .unwrap();
    let store = store(MigrationGate::from(check));
    let topic = store.topic("notes", "").unwrap();
    // Someone wrote into the new network first.
    store
        .receive(&topic.id, 0, &note("x1", PERE, "abans", &[], None))
        .unwrap();
    store
        .receive(
            &topic.id,
            0,
            &note("m1", OWNER, "hola", &[], Some(from_anna)),
        )
        .unwrap();
    let deps = store
        .prepare(
            &topic.id,
            OWNER,
            "note",
            &json!({ "text": "adeu", "by": PERE }),
            Some(&from_pere),
        )
        .unwrap();
    assert_eq!(deps, vec!["m1".to_string()]);
}

#[test]
fn rules_see_who_wrote_what_was_carried_over_wherever_they_look_it_up() {
    let from_anna = origin(ANNA, "old-note");
    let tool = notes_tool();
    let check = MigrationCheck::new(OWNER, &tool, &[migrated("hola", &from_anna)]).unwrap();
    let store = store(MigrationGate::from(check));
    let topic = store.topic("notes", "").unwrap();
    store
        .receive(
            &topic.id,
            0,
            &note("m1", OWNER, "hola", &[], Some(from_anna)),
        )
        .unwrap();
    // ctx.get and validate answer with the original author.
    let op = store
        .logs(&topic.id)
        .unwrap()
        .into_iter()
        .flat_map(|log| log.ops)
        .next()
        .unwrap();
    assert_eq!(op.for_rules()["author"], ANNA);
    assert_eq!(op.for_rules()["origin"]["author"], ANNA);
}
