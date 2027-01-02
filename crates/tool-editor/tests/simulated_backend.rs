use std::sync::Arc;

use serde_json::{Value, json};
use tool::api::ApiCall;
use tool::{
    Author, GenesisNonce, HISTORY_DIR, Tool, ToolBundle, TopicId,
    testing::{TestTool, definition},
};
use tool_editor::{Draft, SimulatedBackend, blank_tool_files};
use tool_node::NodeEvent;
use tool_store::{Database, StoreEvent, ToolStore};

fn me() -> Author {
    Author::fictional("me")
}

fn anna() -> Author {
    Author::fictional("anna")
}

const THEIR_GROUP: &str = "00000000000000000000000000000000000000000000000000000000000000a2";
const NOWHERE: &str = "00000000000000000000000000000000000000000000000000000000000000a3";

fn call(backend: &mut SimulatedBackend, method: &str, args: &[Value]) -> Result<Value, String> {
    let answered = backend.answer(ApiCall::parse(method, args)?);
    answered
        .map(|answered| answered.value)
        .map_err(|refusal| refusal.to_string())
}

fn files(validate: &str) -> ToolBundle {
    list(validate).bundle()
}

fn list(validate: &str) -> TestTool {
    TestTool::new()
        .open_topic("items")
        .op(
            "items",
            "add-item",
            r#"{ "type": "object", "properties": { "text": { "type": "string" } }, "required": ["text"] }"#,
            validate,
        )
        .ephemeral("items", "typing", r#"{ "type": "object", "required": ["who"] }"#)
        .group_topic("secrets")
        .op(
            "secrets",
            "add-secret",
            r#"{ "type": "object" }"#,
            "export function validate() { return true; }",
        )
}

const SOME_TEXT: &str = "export function validate(op) { return op.payload.text.length > 0; }";
const LONG_TEXT: &str = "export function validate(op) { return op.payload.text.length > 4; }";

fn made_just_now(files: ToolBundle) -> (SimulatedBackend, Draft) {
    let made = Arc::new(files.made_by_fictional_author("me").compile().unwrap());
    let empty = Database::open_in_memory().unwrap();
    let backend = SimulatedBackend::new(me(), made.clone(), empty).unwrap();
    (backend, Draft::of_a_new_tool(made))
}

fn new_tool(validate: &str) -> (SimulatedBackend, Draft) {
    made_just_now(files(validate))
}

fn change_draft(backend: &mut SimulatedBackend, draft: &Draft, files: ToolBundle) {
    let next = draft
        .clone()
        .with_files(&files)
        .next_version()
        .compile()
        .unwrap();
    backend.switch_to_version(Arc::new(next)).unwrap();
}

fn items_topic(backend: &mut SimulatedBackend) -> String {
    let items = call(backend, "topic", &[json!("items"), json!("")]).unwrap();
    items.as_str().unwrap().to_string()
}

fn ops(backend: &mut SimulatedBackend, topic: &str) -> Vec<Value> {
    let logs = call(backend, "allLogsForTopic", &[json!(topic)]).unwrap();
    let mut ops = Vec::new();
    for log in logs.as_array().unwrap() {
        let whole_log = [
            json!(topic),
            log["logId"].clone(),
            json!(0),
            log["length"].clone(),
        ];
        let log = call(backend, "getLog", &whole_log).unwrap();
        ops.extend(log.as_array().unwrap().iter().cloned());
    }
    ops.sort_by_key(|op| op["timestamp"].as_u64());
    ops
}

fn texts(backend: &mut SimulatedBackend, topic: &str) -> Vec<String> {
    let ops = ops(backend, topic);
    ops.iter()
        .map(|op| op["payload"]["text"].as_str().unwrap().to_string())
        .collect()
}

fn add(backend: &mut SimulatedBackend, topic: &str, text: &str) -> Result<Value, String> {
    let args = [
        json!(topic),
        json!("add-item"),
        json!({ "text": text }),
        json!({}),
    ];
    call(backend, "createOperation", &args)
}

fn real_list() -> (Arc<Tool>, ToolStore, TopicId) {
    let nonce = GenesisNonce::from([0; 16]);
    let running = files(SOME_TEXT)
        .with_genesis_of(anna(), nonce)
        .compile()
        .unwrap();
    let running = Arc::new(running);
    let real = ToolStore::new(running.clone(), Database::open_in_memory().unwrap()).unwrap();
    real.publish_unsigned_versions().unwrap();
    let items = real
        .topics
        .subscribe_to_open_topic("items", "")
        .unwrap()
        .id();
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

fn on_a_copy_of(running: &Arc<Tool>, real: &ToolStore) -> (SimulatedBackend, Draft) {
    let copied = real.copy_in_memory().unwrap();
    let backend = SimulatedBackend::new(me(), running.clone(), copied).unwrap();
    (backend, Draft::of(running.clone()))
}

#[test]
fn what_is_written_is_validated_by_the_drafts_rules_and_kept_apart() {
    let (mut backend, _) = new_tool(SOME_TEXT);
    let items = items_topic(&mut backend);

    add(&mut backend, &items, "pomes").unwrap();
    let refused = add(&mut backend, &items, "").unwrap_err();
    let misshapen = call(
        &mut backend,
        "createOperation",
        &[json!(items), json!("add-item"), json!({}), json!({})],
    );

    assert!(refused.contains("validate returned false"), "{refused}");
    assert!(misshapen.unwrap_err().contains("schema"));
    assert_eq!(texts(&mut backend, &items), ["pomes"]);
    assert_eq!(ops(&mut backend, &items)[0]["author"], json!(me()));
    assert_eq!(call(&mut backend, "me", &[]).unwrap(), json!(me()));
    assert_eq!(call(&mut backend, "clonedFrom", &[]).unwrap(), Value::Null);
    assert_eq!(
        call(&mut backend, "listTopics", &[]).unwrap(),
        json!([{ "kind": "open", "id": items, "topicType": "items", "key": "" }])
    );
}

#[test]
fn a_tool_reads_each_log_by_position_and_by_time() {
    let (mut backend, _) = new_tool(SOME_TEXT);
    let items = items_topic(&mut backend);
    for text in ["pomes", "pa", "oli"] {
        add(&mut backend, &items, text).unwrap();
        // For each to have a timestamp of its own.
        std::thread::sleep(std::time::Duration::from_millis(1));
    }

    let logs = call(&mut backend, "allLogsForTopic", &[json!(items)]).unwrap();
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
    let middle = call(&mut backend, "getLog", &middle).unwrap();
    assert_eq!(texts_at(middle.clone()), [(1, "pa".to_string())]);

    let at = middle[0]["timestamp"].clone();
    let from_then = [json!(items), my_log.clone(), at.clone(), Value::Null];
    let from_then = call(&mut backend, "getLogByTimestamp", &from_then).unwrap();
    assert_eq!(
        texts_at(from_then),
        [(1, "pa".to_string()), (2, "oli".to_string())]
    );
    let before_then = [json!(items), my_log.clone(), Value::Null, at];
    let before_then = call(&mut backend, "getLogByTimestamp", &before_then).unwrap();
    assert_eq!(texts_at(before_then), [(0, "pomes".to_string())]);

    let no_end = [json!(items), my_log.clone(), json!(0)];
    assert!(call(&mut backend, "getLog", &no_end).is_err());
}

#[test]
fn it_starts_with_a_copy_of_what_the_tool_has_and_nothing_written_leaves_it() {
    let (running, real, real_items) = real_list();
    let (mut backend, _) = on_a_copy_of(&running, &real);

    let items = items_topic(&mut backend);
    assert_eq!(items, real_items.to_string());
    add(&mut backend, &items, "pomes").unwrap();

    assert_eq!(texts(&mut backend, &items), ["llet", "pomes"]);
    let really_there = real.logs.all_logs_for_topic(&real_items).unwrap();
    assert_eq!(really_there.len(), 1);
    assert_eq!(really_there[0].length, 1);
}

#[test]
fn new_rules_clear_what_was_written_here_but_never_the_copy() {
    let (running, real, _) = real_list();
    let (mut backend, draft) = on_a_copy_of(&running, &real);
    let items = items_topic(&mut backend);
    add(&mut backend, &items, "pomes").unwrap();

    let restyled = TestTool::from(&files(SOME_TEXT)).icon("<svg></svg>");
    change_draft(&mut backend, &draft, restyled.bundle());
    assert_eq!(texts(&mut backend, &items), ["llet", "pomes"]);

    change_draft(&mut backend, &draft, files(LONG_TEXT));

    assert_eq!(texts(&mut backend, &items), ["llet"]);
    assert!(add(&mut backend, &items, "pa").is_err());
    add(&mut backend, &items, "formatge").unwrap();
    assert_eq!(texts(&mut backend, &items), ["llet", "formatge"]);

    change_draft(&mut backend, &draft, files(SOME_TEXT));
    assert_eq!(texts(&mut backend, &items), ["llet"]);
    add(&mut backend, &items, "pa").unwrap();
}

#[test]
fn a_new_tool_is_the_one_its_first_version_would_begin() {
    let (mut backend, draft) = made_just_now(blank_tool_files("Compra"));
    assert!(call(&mut backend, "topic", &[json!("items"), json!("")]).is_err());

    change_draft(&mut backend, &draft, files(SOME_TEXT));
    let items = items_topic(&mut backend);
    add(&mut backend, &items, "pa").unwrap();
    change_draft(&mut backend, &draft, files(SOME_TEXT));
    assert_eq!(items_topic(&mut backend), items);
    assert_eq!(texts(&mut backend, &items), ["pa"]);

    let stricter = draft
        .clone()
        .with_files(&files(LONG_TEXT))
        .next_version()
        .compile()
        .unwrap();
    assert_eq!(stricter.genesis().author, me());
    assert_eq!(stricter.genesis().rules, stricter.rules_hash());
    assert!(
        !stricter
            .bundle()
            .files()
            .keys()
            .any(|path| path.starts_with(HISTORY_DIR))
    );
    change_draft(&mut backend, &draft, files(LONG_TEXT));
    let items_now = items_topic(&mut backend);
    assert_ne!(items_now, items);
    assert!(texts(&mut backend, &items_now).is_empty());
    add(&mut backend, &items_now, "formatge").unwrap();
}

#[test]
fn on_its_scenarios_a_tool_has_what_they_write_and_nothing_real() {
    let scenarios = json!({ "items": [
        { "name": "bread", "author": "anna", "type": "add-item", "payload": { "text": "pa" } },
        { "author": "anna", "type": "add-item", "payload": { "text": "" }, "refused": true },
        { "author": "joan", "type": "add-item", "payload": { "text": "sal" } },
    ] });
    let tool = list(SOME_TEXT).scenarios(scenarios.to_string()).compile();
    let mut backend = SimulatedBackend::with_scenario_data(Arc::new(tool)).unwrap();
    let items = items_topic(&mut backend);
    let mut shown = texts(&mut backend, &items);
    shown.sort();
    assert_eq!(shown, ["pa", "sal"]);
    add(&mut backend, &items, "llet").unwrap();
    assert_eq!(texts(&mut backend, &items).len(), 3);
}

#[test]
fn each_call_tells_what_it_changed_as_a_tools_node_would() {
    let (mut backend, _) = new_tool(SOME_TEXT);
    let items = items_topic(&mut backend);
    let group = call(
        &mut backend,
        "createGroup",
        &[json!("secrets"), json!({ "private": true })],
    )
    .unwrap();
    let mut changes = |method: &str, args: &[Value]| {
        let call = ApiCall::parse(method, args).unwrap();
        backend.answer(call).unwrap().events
    };

    let args = [
        json!(items),
        json!("add-item"),
        json!({ "text": "pa" }),
        json!({}),
    ];
    let added = changes("createOperation", &args);
    let joined = changes("addMember", &[group.clone(), json!("joan"), json!("write")]);
    let read = changes("allLogsForTopic", &[json!(items)]);

    let items: TopicId = items.parse().unwrap();
    assert!(added.iter().any(|event| matches!(
        event,
        NodeEvent::Store(StoreEvent::LogGrew(grown)) if grown.topic_id == items && grown.log.length == 1
    )));
    let group: TopicId = serde_json::from_value(group).unwrap();
    assert_eq!(joined, [NodeEvent::MembersChanged(group)]);
    assert!(read.is_empty());
}

#[test]
fn short_lived_messages_are_validated_and_go_nowhere() {
    let (mut backend, _) = new_tool(SOME_TEXT);
    let items = json!(items_topic(&mut backend));

    let sent = call(
        &mut backend,
        "sendEphemeral",
        &[items.clone(), json!("typing"), json!({ "who": "me" })],
    );
    let misshapen = call(
        &mut backend,
        "sendEphemeral",
        &[items.clone(), json!("typing"), json!({})],
    );
    let too_heavy = call(
        &mut backend,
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
fn a_private_group_has_members_and_only_they_write() {
    let (mut backend, draft) = new_tool(SOME_TEXT);
    assert!(call(&mut backend, "topic", &[json!("secrets"), json!("")]).is_err());
    let group = call(
        &mut backend,
        "createGroup",
        &[json!("secrets"), json!({ "private": true })],
    )
    .unwrap();
    let write = |backend: &mut SimulatedBackend, topic: &Value| {
        let args = [topic.clone(), json!("add-secret"), json!({}), json!({})];
        call(backend, "createOperation", &args)
    };
    let members = |backend: &mut SimulatedBackend| {
        let members = call(backend, "getMembers", std::slice::from_ref(&group)).unwrap();
        members.as_array().unwrap().clone()
    };

    write(&mut backend, &group).unwrap();
    let joan = call(
        &mut backend,
        "addMember",
        &[group.clone(), json!("joan's key bundle"), json!("write")],
    )
    .unwrap();

    let with_joan = members(&mut backend);
    assert_eq!(with_joan.len(), 2);
    assert_eq!(with_joan[1], json!({ "member": joan, "access": "write" }));

    change_draft(&mut backend, &draft, files(LONG_TEXT));
    assert_eq!(members(&mut backend).len(), 2);
    assert!(ops(&mut backend, group.as_str().unwrap()).is_empty());
    write(&mut backend, &group).unwrap();

    call(&mut backend, "removeMember", &[group.clone(), joan]).unwrap();
    assert_eq!(members(&mut backend).len(), 1);

    let theirs = call(
        &mut backend,
        "joinGroup",
        &[json!("secrets"), json!(THEIR_GROUP)],
    )
    .unwrap();
    assert!(write(&mut backend, &theirs).is_err());
    let forged = call(
        &mut backend,
        "createOperation",
        &[group.clone(), json!("add-member"), json!({}), json!({})],
    );
    assert!(forged.is_err());
}

#[test]
fn a_public_group_adds_someone_by_their_id_alone() {
    let (mut backend, _draft) = new_tool(SOME_TEXT);
    let joan = json!(Author::fictional("joan"));
    let mut add_to_group = |private: bool| {
        let options = json!({ "private": private });
        let group = call(&mut backend, "createGroup", &[json!("secrets"), options]).unwrap();
        call(&mut backend, "addMember", &[group, joan.clone()])
    };
    assert_eq!(add_to_group(false).unwrap(), joan);
    assert!(add_to_group(true).is_err(), "it needs their key bundle");
}

#[test]
fn the_blank_files_make_a_tool_once_someone_makes_one_of_them() {
    let blank = blank_tool_files("Llista <de> la \"compra\"");
    assert!(!blank.files().contains_key("genesis.json"));
    let tool = blank.made_by_fictional_author("me").compile().unwrap();

    let index = std::str::from_utf8(tool.ui_file("index.html").unwrap()).unwrap();
    assert!(!index.contains("compra"));
    assert!(tool.icon().as_str().contains(">L</text>"));
}

#[test]
fn a_private_group_only_names_blobs_stored_for_it() {
    let (mut backend, _) = new_tool(SOME_TEXT);
    let items = json!(items_topic(&mut backend));
    let secrets = call(
        &mut backend,
        "createGroup",
        &[json!("secrets"), json!({ "private": true })],
    )
    .unwrap();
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

    let add_secret = |backend: &mut SimulatedBackend, blob: &Value| {
        let args = [
            secrets.clone(),
            json!("add-secret"),
            json!({}),
            json!({ "blobs": [blob] }),
        ];
        call(backend, "createOperation", &args)
    };
    let refused = add_secret(&mut backend, &plain).unwrap_err();
    assert!(refused.contains("was not stored for this private group"));
    let never_stored = json!(NOWHERE);
    let refused = add_secret(&mut backend, &never_stored).unwrap_err();
    assert!(refused.contains("is not on this device"));

    let args = [picture, json!("image/png"), json!({ "topic": secrets })];
    let for_secrets = call(&mut backend, "storeBlob", &args).unwrap();
    add_secret(&mut backend, &for_secrets).unwrap();
    let shown = backend.blob(&for_secrets.as_str().unwrap().parse().unwrap());
    assert_eq!(shown, Some((b"foto".to_vec(), "image/png".to_string())));
}

#[test]
fn other_tools_answer_with_made_up_data_that_fits() {
    let mut meals = definition("meals", json!({ "readOnlyHint": true }));
    meals["inputSchema"] = json!({ "type": "object", "required": ["from"] });
    let mut with_examples = definition("prices", json!({ "readOnlyHint": true }));
    with_examples["outputSchema"]["examples"] = json!([{ "pa": 2 }]);
    let asks = "export function query({ method, name, input }, ctx) {
        return ctx[method](name, input);
    }";
    let files = TestTool::new()
        .query("ask", asks)
        .external_query("queries/ask", "meals", &meals)
        .external_query("queries/ask", "prices", &with_examples)
        .bundle();
    let (backend, _) = made_just_now(files);
    let ask = |method: &str, name: &str, input: Value| {
        let input = json!({ "method": method, "name": name, "input": input });
        let answered = SimulatedBackend::try_code(backend.tool().clone(), "queries/ask", input);
        answered.map_err(|error| error.to_string())
    };

    let one = ask("queryTool", "meals", json!({ "from": 1 })).unwrap();
    assert!(one.is_object(), "{one}");
    let all = ask("queryTools", "prices", json!({})).unwrap();
    assert_eq!(all[0]["output"], json!({ "pa": 2 }));

    let misshapen = ask("queryTool", "meals", json!({})).unwrap_err();
    assert!(misshapen.contains("does not fit its schema"), "{misshapen}");
    let unknown = ask("queryTool", "weather", json!({})).unwrap_err();
    assert!(
        unknown.contains("external-queries/weather.json"),
        "{unknown}"
    );
}

#[test]
fn code_is_tried_on_what_the_scenarios_write_and_changes_nothing() {
    let scenarios = json!({ "items": [
        { "author": "anna", "type": "add-item", "payload": { "text": "pa" } },
    ] });
    let adds = "export function mutate({ text }, ctx) {
        const items = ctx.topic('items');
        ctx.createOperation(items, 'add-item', { text });
        return ctx.allLogsForTopic(items).length;
    }";
    let tool = list(SOME_TEXT)
        .scenarios(scenarios.to_string())
        .mutation("add", adds)
        .compile();
    let tool = Arc::new(tool);
    for _ in 0..2 {
        let tried =
            SimulatedBackend::try_code(tool.clone(), "mutations/add", json!({ "text": "oli" }));
        assert_eq!(tried.unwrap(), json!(2));
    }
    let missing = SimulatedBackend::try_code(tool.clone(), "queries/add", json!({}));
    assert!(missing.unwrap_err().to_string().contains("queries/add/"));
}

#[test]
fn a_drafts_mutation_changes_all_or_nothing_and_its_query_sees_it() {
    let tool = TestTool::from(&files(SOME_TEXT))
        .query(
            "texts",
            "export function query(input, ctx) {
                const items = ctx.topic('items');
                return ctx.allLogsForTopic(items)
                    .flatMap(log => ctx.getLog(items, log.logId, 0, log.length))
                    .map(op => op.payload.text);
            }",
        )
        .mutation(
            "add-all",
            "export function mutate({ texts }, ctx) {
                for (const text of texts) ctx.createOperation(ctx.topic('items'), 'add-item', { text });
                return null;
            }",
        )
        .bundle()
        .with_genesis_of(anna(), GenesisNonce::from([0; 16]))
        .compile()
        .unwrap();
    let empty = Database::open_in_memory().unwrap();
    let mut backend = SimulatedBackend::new(me(), Arc::new(tool), empty).unwrap();
    let mut add_all = |texts: Value| {
        let args = [json!("add-all"), json!({ "texts": texts }), json!([])];
        let call = ApiCall::parse("mutate", &args).unwrap();
        let heard = backend.answer(call).map(|answered| answered.events.len());
        let args = [json!("texts"), json!({})];
        let read = call_of(&mut backend, "query", &args);
        (
            heard.map_err(|error| error.to_string()),
            read["output"].clone(),
        )
    };

    let (refused, read) = add_all(json!(["pa", ""]));
    assert!(refused.unwrap_err().contains("validate returned false"));
    assert_eq!(read, json!([]));
    let (heard, read) = add_all(json!(["pa", "llet"]));
    assert!(heard.unwrap() >= 2, "the page hears what it wrote");
    assert_eq!(read, json!(["pa", "llet"]));
}

fn call_of(backend: &mut SimulatedBackend, method: &str, args: &[Value]) -> Value {
    call(backend, method, args).unwrap()
}
