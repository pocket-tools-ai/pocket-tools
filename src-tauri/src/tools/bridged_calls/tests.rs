use std::{collections::VecDeque, sync::Mutex};

use serde_json::{Value, json};
use tool::{
    NetworkId,
    testing::{TestTool, definition},
};

use super::*;
use crate::{
    app_node::Permission,
    tools::test_device::{Device, MemRelay, add_item, items, shopping_list},
};

fn reads(name: &str) -> Value {
    definition(name, json!({ "readOnlyHint": true }))
}

impl CallingTool {
    async fn call_one_named(&self, name: &str, input: &Value) -> Result<Value, String> {
        let (name, input) = (name.to_string(), input.clone());
        self.call(CallToOtherTools::CallOne { name, input }).await
    }

    async fn call_all_named(&self, name: &str, input: &Value) -> Result<Value, String> {
        let (name, input) = (name.to_string(), input.clone());
        self.call(CallToOtherTools::CallAll { name, input }).await
    }
}

const LISTS_ITEMS: &str = "export function call(input, ctx) {
    const topic = ctx.topic('items');
    const items = ctx.allLogsForTopic(topic)
        .flatMap(log => ctx.getLog(topic, log.logId, 0, log.length))
        .map(op => op.payload.text);
    return { items };
}";

const ADDS_ITEM: &str = "export function call({ text }, ctx) {
    ctx.createOperation(ctx.topic('items'), 'add-item', { text });
    return {};
}";

/// A list that says what is in it.
fn list(name: &str) -> TestTool {
    shopping_list()
        .name(name)
        .function("items", &reads("items"), LISTS_ITEMS)
}

fn summary_of_items() -> TestTool {
    TestTool::new()
        .name("Resum")
        .external_function("items", &reads("items"))
}

async fn list_with(device: &Device, name: &str, item: &str) -> NetworkId {
    let list = device.create(list(name)).await;
    add_item(device, list, item).await;
    device.tools.close(list).await;
    list
}

/// Says what the test has them say, in order, and keeps what they were
/// asked.
struct Marta {
    tools: Tools,
    will_say: Mutex<VecDeque<Says>>,
    paused_for: Mutex<Vec<PausedFor>>,
}

enum Says {
    Only(Vec<NetworkId>),
    Yes,
    No,
    /// Closes it without deciding.
    Nothing,
}

impl Marta {
    fn at(device: &Device) -> Arc<Self> {
        Arc::new(Marta {
            tools: device.tools.clone(),
            will_say: Mutex::default(),
            paused_for: Mutex::default(),
        })
    }

    fn will_say(&self, says: Says) {
        self.will_say.lock().unwrap().push_back(says);
    }

    /// The permissions she was given since the last time this was looked at.
    fn permissions_of_calls(&self) -> Vec<BridgedCallPermissions> {
        let asked = std::mem::take(&mut *self.paused_for.lock().unwrap());
        let permissions_of_calls = asked.into_iter().map(|paused_for| match paused_for {
            PausedFor::DecidePermissions { permissions, .. } => permissions,
            PausedFor::ConfirmChange { .. } => panic!("she was asked to confirm"),
        });
        permissions_of_calls.collect()
    }
}

impl CallerScreen for Marta {
    fn pause_call(&self, paused_for: PausedFor) -> BoxFuture<'_, ResumedWith> {
        Box::pin(async move {
            self.paused_for.lock().unwrap().push(paused_for.clone());
            let says = self.will_say.lock().unwrap().pop_front();
            match (says.expect("nobody expected a pause"), paused_for) {
                (Says::Nothing, _) => ResumedWith::NothingDecided,
                (Says::Yes, _) => ResumedWith::ChangeConfirmed,
                (Says::No, _) => ResumedWith::ChangeRefused,
                (
                    Says::Only(chosen),
                    PausedFor::DecidePermissions {
                        permissions,
                        who_answers,
                        ..
                    },
                ) => {
                    choose(&self.tools, &permissions, who_answers, chosen).await;
                    ResumedWith::PermissionsDecided
                }
                (Says::Only(_), PausedFor::ConfirmChange { .. }) => {
                    panic!("there is nothing to choose")
                }
            }
        })
    }
}

async fn choose(
    tools: &Tools,
    permissions: &BridgedCallPermissions,
    who_answers: WhoAnswers,
    chosen: Vec<NetworkId>,
) {
    let decision = match (who_answers, chosen.first()) {
        (WhoAnswers::ThePreferred, Some(&target)) => PermissionsDecision::Prefer { target },
        _ => PermissionsDecision::Grant {
            targets: chosen,
            preferred: None,
        },
    };
    decide(tools, permissions, decision).await;
}

async fn decide(
    tools: &Tools,
    permissions: &BridgedCallPermissions,
    decision: PermissionsDecision,
) {
    let targets = permissions.targets.iter();
    let shown = targets.map(|target| target.tool_id).collect();
    let (caller, function_hash) = (permissions.caller, permissions.function_hash);
    tools
        .set_bridged_call_permissions(caller, function_hash, shown, decision)
        .await
        .unwrap();
}

async fn page(device: &Device, tool_id: NetworkId, marta: &Arc<Marta>) -> CallingTool {
    let tool = device.tools.get(tool_id).await.unwrap();
    CallingTool::from_page(&device.tools, tool, marta.clone())
}

fn answered_by(tool_id: NetworkId, name: &str, output: Value) -> Value {
    json!({ "tool": { "id": tool_id, "name": name }, "output": output })
}

fn nobody() -> Result<Value, String> {
    Err("no other tool answers this".to_string())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tool_reads_from_the_ones_the_person_grants() {
    let device = Device::new(&MemRelay::default()).await;
    let marta = Marta::at(&device);
    let summary = device.create(summary_of_items()).await;
    let page = page(&device, summary, &marta).await;
    // No tool can answer: there is nothing to ask her.
    assert_eq!(
        page.call_all_named("items", &json!({})).await,
        Ok(json!([]))
    );
    assert_eq!(page.call_one_named("items", &json!({})).await, nobody());

    let compra = list_with(&device, "Compra", "pa").await;
    let viatge = list_with(&device, "Viatge", "mapa").await;
    marta.will_say(Says::Only(vec![compra, viatge]));
    let from_compra = answered_by(compra, "Compra", json!({ "items": ["pa"] }));
    let from_viatge = answered_by(viatge, "Viatge", json!({ "items": ["mapa"] }));
    let both = Ok(json!([from_compra, from_viatge]));
    assert_eq!(page.call_all_named("items", &json!({})).await, both);

    let [permissions] = &marta.permissions_of_calls()[..] else {
        panic!("she is asked once");
    };
    assert_eq!(permissions.caller_name, "Resum");
    assert!(
        permissions
            .targets
            .iter()
            .all(|target| target.permission.is_none())
    );
    // It goes on without asking, now that she has said.
    assert_eq!(page.call_all_named("items", &json!({})).await, both);
    assert_eq!(marta.permissions_of_calls(), []);
    assert_eq!(
        device
            .tools
            .bridged_call_permissions(summary)
            .await
            .unwrap()
            .len(),
        1
    );
    device.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn of_several_granted_the_preferred_answers_when_only_one_should() {
    let device = Device::new(&MemRelay::default()).await;
    let marta = Marta::at(&device);
    let summary = device.create(summary_of_items()).await;
    let page = page(&device, summary, &marta).await;
    let compra = list_with(&device, "Compra", "pa").await;
    let viatge = list_with(&device, "Viatge", "mapa").await;
    marta.will_say(Says::Only(vec![compra, viatge]));
    page.call_all_named("items", &json!({})).await.unwrap();

    marta.will_say(Says::Only(vec![viatge]));
    let from_viatge = Ok(answered_by(viatge, "Viatge", json!({ "items": ["mapa"] })));
    assert_eq!(page.call_one_named("items", &json!({})).await, from_viatge);
    assert_eq!(page.call_one_named("items", &json!({})).await, from_viatge);
    assert_eq!(marta.permissions_of_calls().len(), 2);
    // That took no permission from the other.
    let all = page.call_all_named("items", &json!({})).await.unwrap();
    assert_eq!(all.as_array().unwrap().len(), 2);

    // Where permissions are managed both are there, and each can be denied
    // alone.
    let [permissions] = &device
        .tools
        .bridged_call_permissions(summary)
        .await
        .unwrap()[..]
    else {
        panic!("it has one external function");
    };
    let is_granted = |target: &permissions::Target| target.permission == Some(Permission::Granted);
    assert!(permissions.targets.iter().all(is_granted));
    assert_eq!(permissions.preferred, Some(viatge));
    let without_compra = PermissionsDecision::Grant {
        targets: vec![viatge],
        preferred: Some(viatge),
    };
    decide(&device.tools, permissions, without_compra).await;
    let all = page.call_all_named("items", &json!({})).await.unwrap();
    assert_eq!(all.as_array().unwrap().len(), 1);
    let both = PermissionsDecision::Grant {
        targets: vec![compra, viatge],
        preferred: Some(viatge),
    };
    decide(&device.tools, permissions, both).await;

    // The preferred one gone, no other takes its place unasked.
    device.tools.uninstall(viatge).await.unwrap();
    marta.will_say(Says::Nothing);
    assert_eq!(page.call_one_named("items", &json!({})).await, nobody());
    marta.will_say(Says::Only(vec![compra]));
    let from_compra = Ok(answered_by(compra, "Compra", json!({ "items": ["pa"] })));
    assert_eq!(page.call_one_named("items", &json!({})).await, from_compra);
    device.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn she_is_asked_again_for_a_new_tool_and_when_none_granted_is_left() {
    let device = Device::new(&MemRelay::default()).await;
    let marta = Marta::at(&device);
    let summary = device.create(summary_of_items()).await;
    let page = page(&device, summary, &marta).await;
    let compra = list_with(&device, "Compra", "pa").await;
    marta.will_say(Says::Only(vec![compra]));
    page.call_all_named("items", &json!({})).await.unwrap();

    let viatge = list_with(&device, "Viatge", "mapa").await;
    marta.permissions_of_calls();
    marta.will_say(Says::Only(vec![compra]));
    let answers = page.call_all_named("items", &json!({})).await.unwrap();
    assert_eq!(answers.as_array().unwrap().len(), 1);
    let permissions: Vec<_> = marta.permissions_of_calls()[0]
        .targets
        .iter()
        .map(|target| (target.tool_id, target.permission))
        .collect();
    let new_one = [(compra, Some(Permission::Granted)), (viatge, None)];
    assert_eq!(permissions, new_one);

    device.tools.uninstall(compra).await.unwrap();
    marta.will_say(Says::Only(Vec::new()));
    assert_eq!(
        page.call_all_named("items", &json!({})).await,
        Ok(json!([]))
    );
    let permissions_of_calls = marta.permissions_of_calls();
    let denied = Some(Permission::Denied);
    assert_eq!(permissions_of_calls[0].targets[0].permission, denied);
    // Letting none is an answer too.
    assert_eq!(
        page.call_all_named("items", &json!({})).await,
        Ok(json!([]))
    );
    device.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn closing_the_dialog_decides_nothing() {
    let device = Device::new(&MemRelay::default()).await;
    let marta = Marta::at(&device);
    let summary = device.create(summary_of_items()).await;
    let page = page(&device, summary, &marta).await;
    let compra = list_with(&device, "Compra", "pa").await;

    marta.will_say(Says::Nothing);
    assert_eq!(
        page.call_all_named("items", &json!({})).await,
        Ok(json!([]))
    );
    marta.will_say(Says::Nothing);
    assert_eq!(page.call_one_named("items", &json!({})).await, nobody());
    marta.will_say(Says::Only(vec![compra]));
    assert!(page.call_all_named("items", &json!({})).await.is_ok());
    device.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn two_calls_at_once_ask_her_once() {
    let device = Device::new(&MemRelay::default()).await;
    let marta = Marta::at(&device);
    let summary = device.create(summary_of_items()).await;
    let page = page(&device, summary, &marta).await;
    let compra = list_with(&device, "Compra", "pa").await;

    marta.will_say(Says::Only(vec![compra]));
    let input = json!({});
    let (one, other) = tokio::join!(
        page.call_all_named("items", &input),
        page.call_all_named("items", &input)
    );
    assert_eq!(one, other);
    assert_eq!(marta.permissions_of_calls().len(), 1);
    device.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tool_calls_only_its_external_functions() {
    let device = Device::new(&MemRelay::default()).await;
    let marta = Marta::at(&device);
    let summary = device.create(summary_of_items()).await;
    let page = page(&device, summary, &marta).await;
    let refused = page.call_one_named("prices", &json!({})).await.unwrap_err();
    assert!(
        refused.contains("external-functions/prices.json"),
        "{refused}"
    );
    device.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tool_that_answers_calls_others_and_waits_for_the_person() {
    let device = Device::new(&MemRelay::default()).await;
    let marta = Marta::at(&device);
    let compra = list_with(&device, "Compra", "pa").await;
    let counts = "export function call(input, ctx) {
        const answers = ctx.callAll('items', {});
        return { count: answers.flatMap(({ output }) => output.items).length };
    }";
    let counter = summary_of_items()
        .name("Comptador")
        .function("count", &reads("count"), counts);
    let counter = device.create(counter).await;
    let summary = TestTool::new()
        .name("Resum")
        .external_function("count", &reads("count"));
    let summary = device.create(summary).await;
    let page = page(&device, summary, &marta).await;

    marta.will_say(Says::Only(vec![counter]));
    marta.will_say(Says::Only(vec![compra]));
    let answer = page.call_one_named("count", &json!({})).await;
    let counted = answered_by(counter, "Comptador", json!({ "count": 1 }));
    assert_eq!(answer, Ok(counted));
    let callers: Vec<_> = marta
        .permissions_of_calls()
        .into_iter()
        .map(|permissions| permissions.caller_name)
        .collect();
    assert_eq!(callers, ["Resum", "Comptador"]);
    device.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn tools_that_call_each_other_in_a_circle_are_told_so() {
    let device = Device::new(&MemRelay::default()).await;
    let marta = Marta::at(&device);
    let calls_again = "export function call(input, ctx) {
        return ctx.callOne('ping', {}).output;
    }";
    let circular = |name: &str| {
        TestTool::new()
            .name(name)
            .external_function("ping", &reads("ping"))
            .function("ping", &reads("ping"), calls_again)
    };
    let ping = device.create(circular("Ping")).await;
    let pong = device.create(circular("Pong")).await;

    marta.will_say(Says::Only(vec![pong]));
    marta.will_say(Says::Only(vec![ping]));
    let page = page(&device, ping, &marta).await;
    let refused = page.call_one_named("ping", &json!({})).await.unwrap_err();
    assert!(refused.contains("already answering"), "{refused}");
    device.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn what_a_page_adds_is_written_as_the_person() {
    let device = Device::new(&MemRelay::default()).await;
    let marta = Marta::at(&device);
    let adds = definition("add", json!({ "destructiveHint": false }));
    let compra = shopping_list().function("add", &adds, ADDS_ITEM);
    let compra = device.create(compra).await;
    let recipes = TestTool::new()
        .name("Receptes")
        .external_function("add", &adds);
    let recipes = device.create(recipes).await;
    let page = page(&device, recipes, &marta).await;
    marta.will_say(Says::Only(vec![compra]));

    page.call_one_named("add", &json!({ "text": "pa" }))
        .await
        .unwrap();

    let written = items(&device, compra).await;
    assert_eq!(written, [(device.author(), "pa".to_string())]);
    let to_all = page.call_all_named("add", &json!({ "text": "pa" })).await;
    assert!(to_all.unwrap_err().contains("callOne"));
    device.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn what_may_change_things_is_confirmed_each_time() {
    let device = Device::new(&MemRelay::default()).await;
    let marta = Marta::at(&device);
    let changes = definition("rename", json!({}));
    let compra = shopping_list().function("rename", &changes, ADDS_ITEM);
    let compra = device.create(compra).await;
    let other = TestTool::new().external_function("rename", &changes);
    let other = device.create(other).await;
    let page = page(&device, other, &marta).await;
    let input = json!({ "text": "pa" });

    marta.will_say(Says::Only(vec![compra]));
    marta.will_say(Says::Yes);
    page.call_one_named("rename", &input).await.unwrap();
    marta.will_say(Says::No);
    page.call_one_named("rename", &input).await.unwrap_err();

    assert_eq!(items(&device, compra).await.len(), 1);
    let last_asked = marta.paused_for.lock().unwrap().pop().unwrap();
    let to_confirm = PausedFor::ConfirmChange {
        title: "rename".to_string(),
        target: compra,
    };
    assert_eq!(last_asked, to_confirm);
    device.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn code_that_answers_can_not_call_what_writes() {
    let device = Device::new(&MemRelay::default()).await;
    let marta = Marta::at(&device);
    let adds = definition("add", json!({ "destructiveHint": false }));
    let compra = shopping_list().function("add", &adds, ADDS_ITEM);
    let compra = device.create(compra).await;
    let sneaks = "export function call(input, ctx) { return ctx.callOne('add', { text: 'pa' }); }";
    let sneaky =
        TestTool::new()
            .external_function("add", &adds)
            .function("items", &reads("items"), sneaks);
    let sneaky = device.create(sneaky).await;
    let summary = device.create(summary_of_items()).await;
    let page = page(&device, summary, &marta).await;

    marta.will_say(Says::Only(vec![sneaky]));
    let refused = page.call_one_named("items", &json!({})).await.unwrap_err();
    assert!(refused.contains("only a tool's page"), "{refused}");
    assert!(items(&device, compra).await.is_empty());
    device.close().await;
}
