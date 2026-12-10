use std::{collections::BTreeMap, sync::Arc};

use serde_json::{Value, json};
use tool::{Op, Tool, ToolBundle};
use tool_editor::{MockBackend, MockMember, MockTopic, blank};

const ME: &str = "me";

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

fn texts(backend: &mut MockBackend, topic: &str) -> Vec<String> {
    let logs = backend.logs(topic).unwrap();
    let mut ops: Vec<Op> = logs.into_iter().flat_map(|log| log.ops).collect();
    ops.sort_by_key(|op| op.timestamp);
    ops.iter()
        .map(|op| op.payload["text"].as_str().unwrap().to_string())
        .collect()
}

fn add(backend: &mut MockBackend, topic: &str, text: &str) -> Result<Value, String> {
    backend.call(
        "createOperation",
        &[json!(topic), json!("add-item"), json!({ "text": text })],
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
        rules: rules.to_string(),
    }
}

#[test]
fn what_is_written_is_judged_by_the_drafts_rules_and_kept_apart() {
    let mut backend = MockBackend::new(ME.to_string(), tool(SOME_TEXT));
    let items = backend.call("topic", &[json!("items")]).unwrap();
    let items = items.as_str().unwrap();

    add(&mut backend, items, "pomes").unwrap();
    let refused = add(&mut backend, items, "").unwrap_err();
    let misshapen = backend.call(
        "createOperation",
        &[json!(items), json!("add-item"), json!({})],
    );

    assert!(refused.contains("validate returned false"), "{refused}");
    assert!(misshapen.unwrap_err().contains("schema"));
    assert_eq!(texts(&mut backend, items), ["pomes"]);
    let logs = backend.logs(items).unwrap();
    assert_eq!(logs[0].author, ME);
    assert_eq!(backend.call("me", &[]).unwrap(), ME);
    assert_eq!(
        backend.call("listTopics", &[]).unwrap(),
        json!([{ "id": items, "topicType": "items", "key": "" }])
    );
}

#[test]
fn it_starts_with_a_copy_of_what_the_tool_has() {
    let running = tool(SOME_TEXT);
    let rules = running.rules_hash().to_hex().to_string();
    let mut backend = MockBackend::new(ME.to_string(), running);
    let topic = MockTopic {
        id: "the-real-id".to_string(),
        topic_type: "items".to_string(),
        key: String::new(),
    };
    backend.copy_in(topic, vec![real("llet", &rules)], Vec::new());

    // The tool finds its topic under the id it really has.
    let items = backend.call("topic", &[json!("items"), json!("")]).unwrap();
    assert_eq!(items, "the-real-id");
    add(&mut backend, "the-real-id", "pomes").unwrap();

    assert_eq!(texts(&mut backend, "the-real-id"), ["llet", "pomes"]);
}

#[test]
fn new_rules_drop_what_was_written_here_and_no_longer_fits_but_never_the_copy() {
    let running = tool(SOME_TEXT);
    let rules = running.rules_hash().to_hex().to_string();
    let mut backend = MockBackend::new(ME.to_string(), running.clone());
    let topic = MockTopic {
        id: "the-real-id".to_string(),
        topic_type: "items".to_string(),
        key: String::new(),
    };
    backend.copy_in(topic, vec![real("llet", &rules)], Vec::new());
    add(&mut backend, "the-real-id", "pa").unwrap();
    add(&mut backend, "the-real-id", "pomes").unwrap();

    // The draft now wants longer names, as the version after the running one.
    let stricter = ToolBundle::new(files(LONG_TEXT)).unwrap();
    let stricter = Arc::new(stricter.as_version_after(&running).compile().unwrap());
    let dropped = backend.use_tool(stricter.clone());

    assert_eq!(dropped, 1);
    assert_eq!(texts(&mut backend, "the-real-id"), ["llet", "pomes"]);
    // What stayed is as if written under the new rules; the copy is as it was.
    let logs = backend.logs("the-real-id").unwrap();
    let rules_of = |author: &str| {
        let log = logs.iter().find(|log| log.author == author).unwrap();
        log.ops[0].rules.clone()
    };
    assert_eq!(rules_of("anna"), rules);
    assert_eq!(rules_of(ME), stricter.rules_hash().to_hex().to_string());
    assert!(add(&mut backend, "the-real-id", "pa").is_err());

    // A change of the look alone drops nothing.
    assert_eq!(backend.use_tool(stricter), 0);
}

#[test]
fn a_new_tools_topics_keep_their_ids_while_its_rules_change() {
    let empty = Arc::new(blank("Compra").compile().unwrap());
    let mut backend = MockBackend::new(ME.to_string(), empty);
    assert!(backend.call("topic", &[json!("items")]).is_err());

    assert_eq!(backend.use_tool(tool(SOME_TEXT)), 0);
    let items = backend.call("topic", &[json!("items")]).unwrap();
    add(&mut backend, items.as_str().unwrap(), "pomes").unwrap();
    backend.use_tool(tool(LONG_TEXT));

    // Nobody's tool is named after its rules, which just changed.
    assert_eq!(backend.call("topic", &[json!("items")]).unwrap(), items);
    assert_eq!(texts(&mut backend, items.as_str().unwrap()), ["pomes"]);
}

#[test]
fn short_lived_messages_are_checked_and_go_nowhere() {
    let mut backend = MockBackend::new(ME.to_string(), tool(SOME_TEXT));
    let items = backend.call("topic", &[json!("items")]).unwrap();

    let sent = backend.call(
        "sendEphemeral",
        &[items.clone(), json!("typing"), json!({ "who": "me" })],
    );
    let misshapen = backend.call("sendEphemeral", &[items, json!("typing"), json!({})]);

    assert_eq!(sent, Ok(Value::Null));
    assert!(misshapen.is_err());
}

#[test]
fn a_private_topic_has_members_and_only_they_write() {
    let mut backend = MockBackend::new(ME.to_string(), tool(SOME_TEXT));
    assert!(backend.call("topic", &[json!("secrets")]).is_err());
    let space = backend.call("createSpace", &[json!("secrets")]).unwrap();
    let space = space.as_str().unwrap();
    let write = |backend: &mut MockBackend, topic: &str| {
        backend.call(
            "createOperation",
            &[json!(topic), json!("add-secret"), json!({})],
        )
    };

    write(&mut backend, space).unwrap();
    let joan = backend
        .call("addMember", &[json!(space), json!("joan's key bundle")])
        .unwrap();

    let members = backend.members(space).unwrap();
    assert_eq!(members.len(), 2);
    assert_eq!(
        members[1],
        MockMember {
            member: joan.as_str().unwrap().to_string(),
            access: "write".to_string(),
        }
    );
    backend.call("removeMember", &[json!(space), joan]).unwrap();
    assert_eq!(backend.members(space).unwrap().len(), 1);

    // One started elsewhere stays empty and closed: nobody is here to let
    // this device in.
    let theirs = backend
        .call("joinSpace", &[json!("secrets"), json!("their-space")])
        .unwrap();
    assert!(write(&mut backend, theirs.as_str().unwrap()).is_err());
    // Group changes are never a tool's to write.
    let forged = backend.call(
        "createOperation",
        &[json!(space), json!("add-member"), json!({})],
    );
    assert!(forged.is_err());
}

#[test]
fn a_blank_tool_is_a_tool() {
    let tool = blank("Llista <de> la \"compra\"").compile().unwrap();

    assert_eq!(tool.manifest.name, "Llista <de> la \"compra\"");
    assert!(tool.origin().is_none());
    let index = String::from_utf8(tool.files()["index.html"].clone()).unwrap();
    assert!(index.contains("<header>Llista &lt;de&gt; la &quot;compra&quot;</header>"));
    let icon = String::from_utf8(tool.files()["icon.svg"].clone()).unwrap();
    assert!(icon.contains(">L</text>"));
}
