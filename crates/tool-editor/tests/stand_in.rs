use std::sync::Arc;

use serde_json::{Value, json};
use tool::api::{ApiCall, NodeCall};
use tool::{
    Author, GenesisNonce, HISTORY_DIR, Tool, ToolBundle, TopicId,
    testing::{TestTool, definition},
};
use tool_editor::{Draft, StandIn, blank};
use tool_node::NodeEvent;
use tool_store::{Database, StoreEvent, ToolStore};

/// The person editing.
fn me() -> Author {
    Author::stand_in("me")
}

fn anna() -> Author {
    Author::stand_in("anna")
}

const THEIR_SPACE: &str = "00000000000000000000000000000000000000000000000000000000000000a2";
const NOWHERE: &str = "00000000000000000000000000000000000000000000000000000000000000a3";

fn node_call(method: &str, args: &[Value]) -> Result<NodeCall, String> {
    match ApiCall::parse(method, args)? {
        ApiCall::ToNode(call) => Ok(call),
        ApiCall::ToOtherTools(_) => panic!("{method} is not for the node"),
    }
}

/// A call the draft on show makes, as its page does: a method's name and its
/// arguments.
fn call(stand_in: &mut StandIn, method: &str, args: &[Value]) -> Result<Value, String> {
    let answered = stand_in.answer(node_call(method, args)?);
    answered
        .map(|answered| answered.value)
        .map_err(|refusal| refusal.to_string())
}

fn files(validate: &str) -> ToolBundle {
    list(validate).bundle()
}

fn list(validate: &str) -> TestTool {
    TestTool::new()
        .public_topic("items")
        .op(
            "items",
            "add-item",
            r#"{ "type": "object", "properties": { "text": { "type": "string" } }, "required": ["text"] }"#,
            validate,
        )
        .ephemeral("items", "typing", r#"{ "type": "object", "required": ["who"] }"#)
        .private_topic("secrets")
        .op(
            "secrets",
            "add-secret",
            r#"{ "type": "object" }"#,
            "export function validate() { return true; }",
        )
}

const SOME_TEXT: &str = "export function validate(op) { return op.payload.text.length > 0; }";
const LONG_TEXT: &str = "export function validate(op) { return op.payload.text.length > 4; }";

/// A tool this device made and has not published, the draft of its first
/// version, and the stand-in it runs on.
fn made_just_now(files: ToolBundle) -> (StandIn, Draft) {
    let made = Arc::new(files.made_by_stand_in("me").compile().unwrap());
    let empty = Database::open_in_memory().unwrap();
    let stand_in = StandIn::new(me(), made.clone(), empty).unwrap();
    (stand_in, Draft::of_a_new_tool(made))
}

fn new_tool(validate: &str) -> (StandIn, Draft) {
    made_just_now(files(validate))
}

/// The draft becomes these files, as after a change in the editor.
fn change_draft(stand_in: &mut StandIn, draft: &Draft, files: ToolBundle) {
    let next = draft.next_version_of(files).compile().unwrap();
    stand_in.use_tool(Arc::new(next)).unwrap();
}

fn items_topic(stand_in: &mut StandIn) -> String {
    let items = call(stand_in, "topic", &[json!("items"), json!("")]).unwrap();
    items.as_str().unwrap().to_string()
}

/// Every operation of the topic, read as a tool reads it: each log's length,
/// then all of each log. Oldest first by their authors' clocks.
fn ops(stand_in: &mut StandIn, topic: &str) -> Vec<Value> {
    let logs = call(stand_in, "allLogsForTopic", &[json!(topic)]).unwrap();
    let mut ops = Vec::new();
    for log in logs.as_array().unwrap() {
        let whole_log = [
            json!(topic),
            log["logId"].clone(),
            json!(0),
            log["length"].clone(),
        ];
        let log = call(stand_in, "getLog", &whole_log).unwrap();
        ops.extend(log.as_array().unwrap().iter().cloned());
    }
    ops.sort_by_key(|op| op["timestamp"].as_u64());
    ops
}

fn texts(stand_in: &mut StandIn, topic: &str) -> Vec<String> {
    let ops = ops(stand_in, topic);
    ops.iter()
        .map(|op| op["payload"]["text"].as_str().unwrap().to_string())
        .collect()
}

fn add(stand_in: &mut StandIn, topic: &str, text: &str) -> Result<Value, String> {
    let args = [
        json!(topic),
        json!("add-item"),
        json!({ "text": text }),
        json!({}),
    ];
    call(stand_in, "createOperation", &args)
}

/// A shopping list someone made, as a device that has it holds it: with
/// "llet", which Anna wrote under the rules of its first version.
fn real_list() -> (Arc<Tool>, ToolStore, TopicId) {
    let nonce = GenesisNonce::from([0; 16]);
    let running = files(SOME_TEXT).made_by(anna(), nonce).compile().unwrap();
    let running = Arc::new(running);
    let real = ToolStore::new(running.clone(), Database::open_in_memory().unwrap()).unwrap();
    real.publish_unsigned_versions().unwrap();
    let items = real.topics.topic("items", "").unwrap().id();
    real.write_unsigned(
        &items,
        &anna(),
        "add-item",
        json!({ "text": "llet" }),
        vec![],
    )
    .unwrap();
    (running, real, items)
}

fn on_a_copy_of(running: &Arc<Tool>, real: &ToolStore) -> (StandIn, Draft) {
    let copied = real.copy_in_memory().unwrap();
    let stand_in = StandIn::new(me(), running.clone(), copied).unwrap();
    (stand_in, Draft::of(running.clone()))
}

#[test]
fn what_is_written_is_validated_by_the_drafts_rules_and_kept_apart() {
    let (mut stand_in, _) = new_tool(SOME_TEXT);
    let items = items_topic(&mut stand_in);

    add(&mut stand_in, &items, "pomes").unwrap();
    let refused = add(&mut stand_in, &items, "").unwrap_err();
    let misshapen = call(
        &mut stand_in,
        "createOperation",
        &[json!(items), json!("add-item"), json!({}), json!({})],
    );

    assert!(refused.contains("validate returned false"), "{refused}");
    assert!(misshapen.unwrap_err().contains("schema"));
    assert_eq!(texts(&mut stand_in, &items), ["pomes"]);
    assert_eq!(ops(&mut stand_in, &items)[0]["author"], json!(me()));
    assert_eq!(call(&mut stand_in, "me", &[]).unwrap(), json!(me()));
    assert_eq!(
        call(&mut stand_in, "listTopics", &[]).unwrap(),
        json!([{ "kind": "open", "id": items, "topicType": "items", "key": "" }])
    );
}

#[test]
fn a_tool_reads_each_log_by_position_and_by_time() {
    let (mut stand_in, _) = new_tool(SOME_TEXT);
    let items = items_topic(&mut stand_in);
    for text in ["pomes", "pa", "oli"] {
        add(&mut stand_in, &items, text).unwrap();
        // Each at a time of its own, as a person writes them.
        std::thread::sleep(std::time::Duration::from_millis(1));
    }

    let logs = call(&mut stand_in, "allLogsForTopic", &[json!(items)]).unwrap();
    let my_log = json!(tool::LogId::of_author(me()));
    assert_eq!(
        logs,
        json!([{ "logId": my_log, "author": me(), "length": 3 }])
    );
    let texts_at = |ops: Value| -> Vec<(u64, String)> {
        let ops = ops.as_array().unwrap().iter();
        ops.map(|op| {
            assert_eq!(op["logId"], my_log);
            let text = op["payload"]["text"].as_str().unwrap().to_string();
            (op["position"].as_u64().unwrap(), text)
        })
        .collect()
    };

    let middle = [json!(items), my_log.clone(), json!(1), json!(2)];
    let middle = call(&mut stand_in, "getLog", &middle).unwrap();
    assert_eq!(texts_at(middle.clone()), [(1, "pa".to_string())]);

    let at = middle[0]["timestamp"].clone();
    let from_then = [json!(items), my_log.clone(), at.clone(), Value::Null];
    let from_then = call(&mut stand_in, "getLogByTimestamp", &from_then).unwrap();
    assert_eq!(
        texts_at(from_then),
        [(1, "pa".to_string()), (2, "oli".to_string())]
    );
    let before_then = [json!(items), my_log.clone(), Value::Null, at];
    let before_then = call(&mut stand_in, "getLogByTimestamp", &before_then).unwrap();
    assert_eq!(texts_at(before_then), [(0, "pomes".to_string())]);

    let no_end = [json!(items), my_log.clone(), json!(0)];
    assert!(call(&mut stand_in, "getLog", &no_end).is_err());
}

#[test]
fn it_starts_with_a_copy_of_what_the_tool_has_and_nothing_written_leaves_it() {
    let (running, real, real_items) = real_list();
    let (mut stand_in, _) = on_a_copy_of(&running, &real);

    // The tool finds its topic under the id it really has.
    let items = items_topic(&mut stand_in);
    assert_eq!(items, real_items.to_string());
    add(&mut stand_in, &items, "pomes").unwrap();

    assert_eq!(texts(&mut stand_in, &items), ["llet", "pomes"]);
    let really_there = real.logs.all_logs_for_topic(&real_items).unwrap();
    assert_eq!(really_there.len(), 1);
    assert_eq!(really_there[0].length, 1);
}

#[test]
fn new_rules_clear_what_was_written_here_but_never_the_copy() {
    let (running, real, _) = real_list();
    let (mut stand_in, draft) = on_a_copy_of(&running, &real);
    let items = items_topic(&mut stand_in);
    add(&mut stand_in, &items, "pomes").unwrap();

    // A change of the look alone clears nothing.
    let restyled = TestTool::from(&files(SOME_TEXT)).icon("<svg></svg>");
    change_draft(&mut stand_in, &draft, restyled.bundle());
    assert_eq!(texts(&mut stand_in, &items), ["llet", "pomes"]);

    // The draft now wants longer names, as the version after the running
    // one. "llet" is shorter, and stays: it is valid by the rules of its day.
    change_draft(&mut stand_in, &draft, files(LONG_TEXT));

    assert_eq!(texts(&mut stand_in, &items), ["llet"]);
    assert!(add(&mut stand_in, &items, "pa").is_err());
    add(&mut stand_in, &items, "formatge").unwrap();
    assert_eq!(texts(&mut stand_in, &items), ["llet", "formatge"]);

    // And back to the rules the tool runs, which its author did publish.
    change_draft(&mut stand_in, &draft, files(SOME_TEXT));
    assert_eq!(texts(&mut stand_in, &items), ["llet"]);
    add(&mut stand_in, &items, "pa").unwrap();
}

#[test]
fn a_new_tool_is_the_one_its_first_version_would_begin() {
    let (mut stand_in, draft) = made_just_now(blank("Compra"));
    assert!(call(&mut stand_in, "topic", &[json!("items"), json!("")]).is_err());

    change_draft(&mut stand_in, &draft, files(SOME_TEXT));
    let items = items_topic(&mut stand_in);
    add(&mut stand_in, &items, "pa").unwrap();
    // The same rules: the same tool, with what was written in it.
    change_draft(&mut stand_in, &draft, files(SOME_TEXT));
    assert_eq!(items_topic(&mut stand_in), items);
    assert_eq!(texts(&mut stand_in, &items), ["pa"]);

    // Nothing was published under the rules it had, so with others it
    // begins with those, as its first version will: the same author's,
    // with no past, and named after them.
    let stricter = draft.next_version_of(files(LONG_TEXT)).compile().unwrap();
    assert_eq!(stricter.genesis().author, me());
    assert_eq!(stricter.genesis().rules, stricter.rules_hash());
    assert!(
        !stricter
            .bundle()
            .files()
            .keys()
            .any(|path| path.starts_with(HISTORY_DIR))
    );
    change_draft(&mut stand_in, &draft, files(LONG_TEXT));
    let items_now = items_topic(&mut stand_in);
    assert_ne!(items_now, items);
    assert!(texts(&mut stand_in, &items_now).is_empty());
    add(&mut stand_in, &items_now, "formatge").unwrap();
}

#[test]
fn on_its_scenarios_a_tool_has_what_they_write_and_nothing_real() {
    let scenarios = json!({ "items": [
        { "name": "bread", "author": "anna", "type": "add-item", "payload": { "text": "pa" } },
        { "author": "anna", "type": "add-item", "payload": { "text": "" }, "refused": true },
        { "author": "joan", "type": "add-item", "payload": { "text": "sal" } },
    ] });
    let tool = list(SOME_TEXT).scenarios(scenarios.to_string()).compile();
    let mut stand_in = StandIn::on_scenarios(Arc::new(tool)).unwrap();
    let items = items_topic(&mut stand_in);
    let mut shown = texts(&mut stand_in, &items);
    shown.sort();
    assert_eq!(shown, ["pa", "sal"]);
    add(&mut stand_in, &items, "llet").unwrap();
    assert_eq!(texts(&mut stand_in, &items).len(), 3);
}

#[test]
fn each_call_tells_what_it_changed_as_a_tools_node_would() {
    let (mut stand_in, _) = new_tool(SOME_TEXT);
    let items = items_topic(&mut stand_in);
    let space = call(&mut stand_in, "createSpace", &[json!("secrets")]).unwrap();
    let mut changes = |method: &str, args: &[Value]| {
        let call = node_call(method, args).unwrap();
        stand_in.answer(call).unwrap().events
    };

    let args = [
        json!(items),
        json!("add-item"),
        json!({ "text": "pa" }),
        json!({}),
    ];
    let added = changes("createOperation", &args);
    let joined = changes("addMember", &[space.clone(), json!("joan"), json!("write")]);
    let read = changes("allLogsForTopic", &[json!(items)]);

    let items: TopicId = items.parse().unwrap();
    assert!(added.iter().any(|event| matches!(
        event,
        NodeEvent::Store(StoreEvent::LogGrew(grown)) if grown.topic_id == items && grown.log.length == 1
    )));
    let space: TopicId = serde_json::from_value(space).unwrap();
    assert_eq!(joined, [NodeEvent::MembersChanged(space)]);
    assert!(read.is_empty());
}

#[test]
fn short_lived_messages_are_validated_and_go_nowhere() {
    let (mut stand_in, _) = new_tool(SOME_TEXT);
    let items = json!(items_topic(&mut stand_in));

    let sent = call(
        &mut stand_in,
        "sendEphemeral",
        &[items.clone(), json!("typing"), json!({ "who": "me" })],
    );
    let misshapen = call(
        &mut stand_in,
        "sendEphemeral",
        &[items.clone(), json!("typing"), json!({})],
    );
    let too_heavy = call(
        &mut stand_in,
        "sendEphemeral",
        &[items, json!("typing"), json!({ "who": "me".repeat(4096) })],
    );

    assert_eq!(sent, Ok(Value::Null));
    assert!(misshapen.is_err());
    assert!(
        too_heavy
            .unwrap_err()
            .contains("short-lived messages take up to")
    );
}

#[test]
fn a_private_topic_has_members_and_only_they_write() {
    let (mut stand_in, draft) = new_tool(SOME_TEXT);
    assert!(call(&mut stand_in, "topic", &[json!("secrets"), json!("")]).is_err());
    let space = call(&mut stand_in, "createSpace", &[json!("secrets")]).unwrap();
    let write = |stand_in: &mut StandIn, topic: &Value| {
        let args = [topic.clone(), json!("add-secret"), json!({}), json!({})];
        call(stand_in, "createOperation", &args)
    };
    let members = |stand_in: &mut StandIn| {
        let members = call(stand_in, "getMembers", std::slice::from_ref(&space)).unwrap();
        members.as_array().unwrap().clone()
    };

    write(&mut stand_in, &space).unwrap();
    let joan = call(
        &mut stand_in,
        "addMember",
        &[space.clone(), json!("joan's key bundle"), json!("write")],
    )
    .unwrap();

    let with_joan = members(&mut stand_in);
    assert_eq!(with_joan.len(), 2);
    assert_eq!(with_joan[1], json!({ "member": joan, "access": "write" }));

    // The topic and who is in it outlast a change of the rules; what was
    // written in it does not.
    change_draft(&mut stand_in, &draft, files(LONG_TEXT));
    assert_eq!(members(&mut stand_in).len(), 2);
    assert!(ops(&mut stand_in, space.as_str().unwrap()).is_empty());
    write(&mut stand_in, &space).unwrap();

    call(&mut stand_in, "removeMember", &[space.clone(), joan]).unwrap();
    assert_eq!(members(&mut stand_in).len(), 1);

    // One started elsewhere stays empty and closed: nobody is here to let
    // this device in.
    let theirs = call(
        &mut stand_in,
        "joinSpace",
        &[json!("secrets"), json!(THEIR_SPACE)],
    )
    .unwrap();
    assert!(write(&mut stand_in, &theirs).is_err());
    // Group changes are never a tool's to write.
    let forged = call(
        &mut stand_in,
        "createOperation",
        &[space.clone(), json!("add-member"), json!({}), json!({})],
    );
    assert!(forged.is_err());
}

#[test]
fn the_blank_files_make_a_tool_once_someone_makes_one_of_them() {
    let blank = blank("Llista <de> la \"compra\"");
    assert!(!blank.files().contains_key("genesis.json"));
    let tool = blank.made_by_stand_in("me").compile().unwrap();

    // The page asks what it is called.
    let index = std::str::from_utf8(tool.ui_file("index.html").unwrap()).unwrap();
    assert!(!index.contains("compra"));
    assert!(tool.icon().as_str().contains(">L</text>"));
}

#[test]
fn a_private_topic_only_names_blobs_stored_for_it() {
    let (mut stand_in, _) = new_tool(SOME_TEXT);
    let items = json!(items_topic(&mut stand_in));
    let secrets = call(&mut stand_in, "createSpace", &[json!("secrets")]).unwrap();
    // "foto", in base64.
    let picture = json!("Zm90bw==");
    let mut store = |options: Value| {
        let args = [picture.clone(), json!("image/png"), options];
        call(&mut stand_in, "storeBlob", &args)
    };
    let plain = store(json!({})).unwrap();
    assert_eq!(store(json!({ "topic": items })).unwrap(), plain);
    assert!(store(json!({ "topic": NOWHERE })).is_err());
    assert!(store(json!({ "topic": 7 })).is_err());

    let add_secret = |stand_in: &mut StandIn, blob: &Value| {
        let args = [
            secrets.clone(),
            json!("add-secret"),
            json!({}),
            json!({ "blobs": [blob] }),
        ];
        call(stand_in, "createOperation", &args)
    };
    let refused = add_secret(&mut stand_in, &plain).unwrap_err();
    assert!(refused.contains("was not stored for this private topic"));
    let never_stored = json!(NOWHERE);
    let refused = add_secret(&mut stand_in, &never_stored).unwrap_err();
    assert!(refused.contains("is not on this device"));

    let args = [picture, json!("image/png"), json!({ "topic": secrets })];
    let for_secrets = call(&mut stand_in, "storeBlob", &args).unwrap();
    add_secret(&mut stand_in, &for_secrets).unwrap();
    let shown = stand_in.blob(&for_secrets.as_str().unwrap().parse().unwrap());
    assert_eq!(shown, Some((b"foto".to_vec(), "image/png".to_string())));
}

#[test]
fn other_tools_answer_with_made_up_data_that_fits() {
    let mut meals = definition("meals", json!({ "readOnlyHint": true }));
    meals["inputSchema"] = json!({ "type": "object", "required": ["from"] });
    let mut with_examples = definition("prices", json!({ "readOnlyHint": true }));
    with_examples["outputSchema"]["examples"] = json!([{ "pa": 2 }]);
    let files = TestTool::new()
        .external_function("meals", &meals)
        .external_function("prices", &with_examples)
        .bundle();
    let (stand_in, _) = made_just_now(files);
    let answer = |method: &str, args: &[Value]| match ApiCall::parse(method, args) {
        Ok(ApiCall::ToOtherTools(call)) => stand_in.call_made_up_tool(&call),
        other => panic!("{method} is not for other tools: {other:?}"),
    };

    let one = answer("callOne", &[json!("meals"), json!({ "from": 1 })]).unwrap();
    assert!(one["output"].is_object(), "{one}");
    let all = answer("callAll", &[json!("prices"), json!({})]).unwrap();
    assert_eq!(all[0]["output"], json!({ "pa": 2 }));

    let misshapen = answer("callOne", &[json!("meals"), json!({})]).unwrap_err();
    assert!(misshapen.contains("input schema"), "{misshapen}");
    let unknown = answer("callOne", &[json!("weather"), json!({})]).unwrap_err();
    assert!(
        unknown.contains("external-functions/weather.json"),
        "{unknown}"
    );
}
