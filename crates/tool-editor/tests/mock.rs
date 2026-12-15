use std::{collections::BTreeMap, sync::Arc};

use serde_json::{Value, json};
use tool::{Op, Tool, ToolBundle, api::Member};
use tool_editor::{MockBackend, MockTopic, blank};
use tool_store::Call;

const ME: &str = "me";
const REAL_ID: &str = "00000000000000000000000000000000000000000000000000000000000000a1";
const THEIR_SPACE: &str = "00000000000000000000000000000000000000000000000000000000000000a2";
const NOWHERE: &str = "00000000000000000000000000000000000000000000000000000000000000a3";

/// A call the draft on show makes. The stand-in answers at once, so a test
/// needs nothing more than a runtime that waits for it.
fn call(backend: &mut MockBackend, method: &str, args: &[Value]) -> Result<Value, String> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    runtime.block_on(backend.answer(Call::parse(method, args)?))
}

fn files(validate: &str) -> BTreeMap<String, Vec<u8>> {
    [
        ("manifest.json", r#"{ "name": "Compra", "icon": "icon.svg" }"#),
        ("icon.svg", "<svg/>"),
        ("topics/items/topic.json", r#"{ "private": false }"#),
        (
            "topics/items/ops/add-item/schema.json",
            r#"{ "type": "object", "properties": { "text": { "type": "string" } }, "required": ["text"] }"#,
        ),
        ("topics/items/ops/add-item/validate.js", validate),
        (
            "topics/items/ephemeral/typing/schema.json",
            r#"{ "type": "object", "required": ["who"] }"#,
        ),
        ("topics/secrets/topic.json", r#"{ "private": true }"#),
        (
            "topics/secrets/ops/add-secret/schema.json",
            r#"{ "type": "object" }"#,
        ),
        (
            "topics/secrets/ops/add-secret/validate.js",
            "export function validate() { return true; }",
        ),
    ]
    .into_iter()
    .map(|(path, contents)| (path.to_string(), contents.as_bytes().to_vec()))
    .collect()
}

const SOME_TEXT: &str = "export function validate(op) { return op.payload.text.length > 0; }";
const LONG_TEXT: &str = "export function validate(op) { return op.payload.text.length > 4; }";

fn tool(validate: &str) -> Arc<Tool> {
    Arc::new(ToolBundle::new(files(validate)).unwrap().compile().unwrap())
}

fn texts(backend: &MockBackend, topic: &str) -> Vec<String> {
    let logs = backend.logs(topic).unwrap();
    let mut ops: Vec<Op> = logs.into_iter().flat_map(|log| log.ops).collect();
    ops.sort_by_key(|op| op.timestamp);
    ops.iter()
        .map(|op| op.payload["text"].as_str().unwrap().to_string())
        .collect()
}

fn add(backend: &mut MockBackend, topic: &str, text: &str) -> Result<Value, String> {
    call(
        backend,
        "createOperation",
        &[
            json!(topic),
            json!("add-item"),
            json!({ "text": text }),
            json!({}),
        ],
    )
}

/// An operation the tool really has, written by someone else long ago.
fn real(text: &str, rules: &str) -> Op {
    Op {
        hash: format!("{text:0>64}"),
        author: "anna".to_string(),
        timestamp: 1,
        op_type: "add-item".to_string(),
        payload: json!({ "text": text }),
        deps: Vec::new(),
        blobs: Vec::new(),
        rules: rules.to_string(),
    }
}

#[test]
fn what_is_written_is_judged_by_the_drafts_rules_and_kept_apart() {
    let mut backend = MockBackend::new(ME.to_string(), tool(SOME_TEXT));
    let items = call(&mut backend, "topic", &[json!("items"), json!("")]).unwrap();
    let items = items.as_str().unwrap();

    add(&mut backend, items, "pomes").unwrap();
    let refused = add(&mut backend, items, "").unwrap_err();
    let misshapen = call(
        &mut backend,
        "createOperation",
        &[json!(items), json!("add-item"), json!({}), json!({})],
    );

    assert!(refused.contains("validate returned false"), "{refused}");
    assert!(misshapen.unwrap_err().contains("schema"));
    assert_eq!(texts(&backend, items), ["pomes"]);
    let logs = backend.logs(items).unwrap();
    assert_eq!(logs[0].author, ME);
    assert_eq!(call(&mut backend, "me", &[]).unwrap(), ME);
    assert_eq!(
        call(&mut backend, "listTopics", &[]).unwrap(),
        json!([{ "id": items, "topicType": "items", "key": "" }])
    );
}

#[test]
fn a_tool_reads_each_log_by_position_and_by_time() {
    let mut backend = MockBackend::new(ME.to_string(), tool(SOME_TEXT));
    let items = call(&mut backend, "topic", &[json!("items"), json!("")]).unwrap();
    let items = items.as_str().unwrap();
    for text in ["pomes", "pa", "oli"] {
        add(&mut backend, items, text).unwrap();
    }

    let logs = call(&mut backend, "allLogsForTopic", &[json!(items)]).unwrap();
    assert_eq!(logs, json!([{ "logId": ME, "author": ME, "length": 3 }]));
    let texts_at = |ops: Value| -> Vec<(u64, String)> {
        let ops = ops.as_array().unwrap().iter();
        ops.map(|op| {
            assert_eq!(op["logId"], ME);
            let text = op["payload"]["text"].as_str().unwrap().to_string();
            (op["position"].as_u64().unwrap(), text)
        })
        .collect()
    };

    let middle = [json!(items), json!(ME), json!(1), json!(2)];
    let middle = call(&mut backend, "getLog", &middle).unwrap();
    assert_eq!(texts_at(middle.clone()), [(1, "pa".to_string())]);

    let at = middle[0]["timestamp"].clone();
    let from_then = [json!(items), json!(ME), at.clone(), Value::Null];
    let from_then = call(&mut backend, "getLogByTimestamp", &from_then).unwrap();
    assert_eq!(
        texts_at(from_then),
        [(1, "pa".to_string()), (2, "oli".to_string())]
    );
    let before_then = [json!(items), json!(ME), Value::Null, at];
    let before_then = call(&mut backend, "getLogByTimestamp", &before_then).unwrap();
    assert_eq!(texts_at(before_then), [(0, "pomes".to_string())]);

    let no_end = [json!(items), json!(ME), json!(0)];
    assert!(call(&mut backend, "getLog", &no_end).is_err());
}

#[test]
fn it_starts_with_a_copy_of_what_the_tool_has() {
    let running = tool(SOME_TEXT);
    let rules = running.rules_hash().to_string();
    let mut backend = MockBackend::new(ME.to_string(), running);
    let topic = MockTopic {
        id: REAL_ID.to_string(),
        topic_type: "items".to_string(),
        key: String::new(),
    };
    backend.copy_in(topic, vec![real("llet", &rules)], Vec::new());

    // The tool finds its topic under the id it really has.
    let items = call(&mut backend, "topic", &[json!("items"), json!("")]).unwrap();
    assert_eq!(items, REAL_ID);
    add(&mut backend, REAL_ID, "pomes").unwrap();

    assert_eq!(texts(&backend, REAL_ID), ["llet", "pomes"]);
}

#[test]
fn new_rules_clear_what_was_written_here_but_never_the_copy() {
    let running = tool(SOME_TEXT);
    let rules = running.rules_hash().to_string();
    let mut backend = MockBackend::new(ME.to_string(), running.clone());
    let topic = MockTopic {
        id: REAL_ID.to_string(),
        topic_type: "items".to_string(),
        key: String::new(),
    };
    backend.copy_in(topic, vec![real("llet", &rules)], Vec::new());
    add(&mut backend, REAL_ID, "pomes").unwrap();

    // A change of the look alone clears nothing.
    backend.use_tool(tool(SOME_TEXT));
    assert_eq!(texts(&backend, REAL_ID), ["llet", "pomes"]);

    // The draft now wants longer names, as the version after the running one.
    let stricter = ToolBundle::new(files(LONG_TEXT)).unwrap();
    let stricter = Arc::new(stricter.as_version_after(&running).compile().unwrap());
    backend.use_tool(stricter);

    assert_eq!(texts(&backend, REAL_ID), ["llet"]);
    assert!(add(&mut backend, REAL_ID, "pa").is_err());
    add(&mut backend, REAL_ID, "formatge").unwrap();
    assert_eq!(texts(&backend, REAL_ID), ["llet", "formatge"]);
}

#[test]
fn a_new_tools_topics_keep_their_ids_while_its_rules_change() {
    let empty = Arc::new(blank("Compra").compile().unwrap());
    let mut backend = MockBackend::new(ME.to_string(), empty);
    assert!(call(&mut backend, "topic", &[json!("items"), json!("")]).is_err());

    backend.use_tool(tool(SOME_TEXT));
    let items = call(&mut backend, "topic", &[json!("items"), json!("")]).unwrap();
    backend.use_tool(tool(LONG_TEXT));

    // Nobody's tool is named after its rules, which just changed.
    assert_eq!(
        call(&mut backend, "topic", &[json!("items"), json!("")]).unwrap(),
        items
    );
}

#[test]
fn short_lived_messages_are_checked_and_go_nowhere() {
    let mut backend = MockBackend::new(ME.to_string(), tool(SOME_TEXT));
    let items = call(&mut backend, "topic", &[json!("items"), json!("")]).unwrap();

    let sent = call(
        &mut backend,
        "sendEphemeral",
        &[items.clone(), json!("typing"), json!({ "who": "me" })],
    );
    let misshapen = call(
        &mut backend,
        "sendEphemeral",
        &[items, json!("typing"), json!({})],
    );

    assert_eq!(sent, Ok(Value::Null));
    assert!(misshapen.is_err());
}

#[test]
fn a_private_topic_has_members_and_only_they_write() {
    let mut backend = MockBackend::new(ME.to_string(), tool(SOME_TEXT));
    assert!(call(&mut backend, "topic", &[json!("secrets"), json!("")]).is_err());
    let space = call(&mut backend, "createSpace", &[json!("secrets")]).unwrap();
    let space = space.as_str().unwrap();
    let write = |backend: &mut MockBackend, topic: &str| {
        call(
            backend,
            "createOperation",
            &[json!(topic), json!("add-secret"), json!({}), json!({})],
        )
    };

    write(&mut backend, space).unwrap();
    let joan = call(
        &mut backend,
        "addMember",
        &[json!(space), json!("joan's key bundle"), json!("write")],
    )
    .unwrap();

    let members = backend.members(space).unwrap();
    assert_eq!(members.len(), 2);
    assert_eq!(
        members[1],
        Member {
            member: joan.as_str().unwrap().to_string(),
            access: "write".to_string(),
        }
    );
    call(&mut backend, "removeMember", &[json!(space), joan]).unwrap();
    assert_eq!(backend.members(space).unwrap().len(), 1);

    // One started elsewhere stays empty and closed: nobody is here to let
    // this device in.
    let theirs = call(
        &mut backend,
        "joinSpace",
        &[json!("secrets"), json!(THEIR_SPACE)],
    )
    .unwrap();
    assert!(write(&mut backend, theirs.as_str().unwrap()).is_err());
    // Group changes are never a tool's to write.
    let forged = call(
        &mut backend,
        "createOperation",
        &[json!(space), json!("add-member"), json!({}), json!({})],
    );
    assert!(forged.is_err());
}

#[test]
fn a_blank_tool_is_a_tool() {
    let tool = blank("Llista <de> la \"compra\"").compile().unwrap();

    assert_eq!(tool.manifest.name, "Llista <de> la \"compra\"");
    assert!(tool.genesis().is_none());
    // Renaming changes only the manifest, which the page reads its name from.
    let index = String::from_utf8(tool.files()["index.html"].clone()).unwrap();
    assert!(!index.contains("compra"));
    let icon = String::from_utf8(tool.files()["icon.svg"].clone()).unwrap();
    assert!(icon.contains(">L</text>"));
}

#[test]
fn a_private_topic_only_names_blobs_stored_for_it() {
    let mut backend = MockBackend::new(ME.to_string(), tool(SOME_TEXT));
    let items = call(&mut backend, "topic", &[json!("items"), json!("")]).unwrap();
    let secrets = call(&mut backend, "createSpace", &[json!("secrets")]).unwrap();
    // "foto", in base64.
    let picture = json!("Zm90bw==");
    let mut store = |options: Value| {
        let args = [picture.clone(), json!("image/png"), options];
        call(&mut backend, "storeBlob", &args)
    };
    let plain = store(json!({})).unwrap();
    assert_eq!(store(json!({ "topic": items })).unwrap(), plain);
    assert!(store(json!({ "topic": NOWHERE })).is_err());
    assert!(store(json!({ "topic": 7 })).is_err());

    let add_secret = |backend: &mut MockBackend, blob: &Value| {
        let args = [
            secrets.clone(),
            json!("add-secret"),
            json!({}),
            json!({ "blobs": [blob] }),
        ];
        call(backend, "createOperation", &args)
    };
    let refused = add_secret(&mut backend, &plain).unwrap_err();
    assert!(refused.contains("was not stored for this private topic"));

    let args = [picture, json!("image/png"), json!({ "topic": secrets })];
    let for_secrets = call(&mut backend, "storeBlob", &args).unwrap();
    add_secret(&mut backend, &for_secrets).unwrap();
}
