use std::{collections::VecDeque, sync::Mutex};

use serde_json::{Value, json};
use tool::{
    ToolId,
    api::CallOneOptions,
    testing::{TestTool, definition},
};

use super::*;
use crate::{
    ToolsRuntimeError,
    personal_space::Permission,
    testing::{Device, MemRelay, add_item, read_items, shopping_list},
};

fn reads(name: &str) -> Value {
    definition(name, json!({ "readOnlyHint": true }))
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

async fn list_with(device: &Device, name: &str, item: &str) -> ToolId {
    let list = device.create(list(name)).await;
    add_item(device, list, item).await;
    device.tools.close(list).await;
    list
}

struct Marta {
    tools: ToolsRuntime,
    will_say: Mutex<VecDeque<Says>>,
    asked: Mutex<Vec<DecisionNeeded>>,
}

enum Says {
    Only(Vec<ToolId>),
    OnlyThisTime(Vec<ToolId>),
    Yes,
    No,
    Nothing,
}

impl Marta {
    fn at(device: &Device) -> Arc<Self> {
        Arc::new(Marta {
            tools: device.tools.clone(),
            will_say: Mutex::default(),
            asked: Mutex::default(),
        })
    }

    fn will_say(&self, says: Says) {
        self.will_say.lock().unwrap().push_back(says);
    }

    /// The permissions she was given since the last time this was looked at.
    fn take_permissions_asked(&self) -> Vec<BridgedCallPermissions> {
        let asked = std::mem::take(&mut *self.asked.lock().unwrap());
        let permissions_of_calls = asked.into_iter().map(|needed| match needed {
            DecisionNeeded::Permissions { permissions, .. } => permissions,
            DecisionNeeded::Confirmation { .. } => panic!("she was asked to confirm"),
        });
        permissions_of_calls.collect()
    }
}

/// Calls again each time she decides, as `ui/src/lib/tool-api.ts` does.
struct Page {
    tool: Arc<Tool>,
    marta: Arc<Marta>,
    allowed_for_now: Mutex<Vec<AllowedForNow>>,
}

impl Page {
    async fn call(&self, call: CallToOtherTools) -> Result<Value, String> {
        let Page {
            tool,
            marta,
            allowed_for_now,
        } = self;
        let mut left_undecided = Vec::new();
        let mut confirmed_target = None;
        loop {
            let calling_tool = CallingTool::from_page(
                &marta.tools,
                tool.clone(),
                left_undecided.clone(),
                allowed_for_now.lock().unwrap().clone(),
                confirmed_target,
            );
            let needed = match calling_tool.call(call.clone()).await {
                Ok(value) => return Ok(value),
                Err(BridgedCallError::Failed(why)) => return Err(why),
                Err(BridgedCallError::DecisionNeeded(needed)) => *needed,
            };
            marta.asked.lock().unwrap().push(needed.clone());
            let says = marta.will_say.lock().unwrap().pop_front();
            match (says.expect("nobody expected a question"), needed) {
                (
                    Says::Only(chosen),
                    DecisionNeeded::Permissions {
                        permissions,
                        call_targets,
                        ..
                    },
                ) => choose(&marta.tools, &permissions, call_targets, chosen).await,
                (
                    Says::Nothing,
                    DecisionNeeded::Permissions {
                        permissions,
                        call_targets,
                        ..
                    },
                ) => left_undecided.push(UndecidedCall {
                    caller: permissions.caller,
                    function_hash: permissions.function_hash,
                    call_targets,
                }),
                (
                    Says::OnlyThisTime(targets),
                    DecisionNeeded::Permissions {
                        permissions,
                        call_targets,
                        ..
                    },
                ) => allowed_for_now.lock().unwrap().push(AllowedForNow {
                    caller: permissions.caller,
                    function_hash: permissions.function_hash,
                    call_targets,
                    targets,
                }),
                (Says::Yes, DecisionNeeded::Confirmation { target, .. }) => {
                    confirmed_target = Some(target);
                }
                (Says::No, DecisionNeeded::Confirmation { .. }) => {
                    return Err("she did not allow it".to_string());
                }
                (_, needed) => panic!("that is no answer to {needed:?}"),
            }
        }
    }

    async fn call_one_named(&self, name: &str, input: &Value) -> Result<Value, String> {
        let (name, input) = (name.to_string(), input.clone());
        let options = CallOneOptions::default();
        let call = CallToOtherTools::CallOne {
            name,
            input,
            options,
        };
        self.call(call).await
    }

    async fn call_only(&self, tool: ToolId, name: &str) -> Result<Value, String> {
        let call = CallToOtherTools::CallOne {
            name: name.to_string(),
            input: json!({}),
            options: CallOneOptions { tool: Some(tool) },
        };
        self.call(call).await
    }

    async fn call_all_named(&self, name: &str, input: &Value) -> Result<Value, String> {
        let (name, input) = (name.to_string(), input.clone());
        self.call(CallToOtherTools::CallAll { name, input }).await
    }
}

async fn choose(
    tools: &ToolsRuntime,
    permissions: &BridgedCallPermissions,
    call_targets: CallTargets,
    chosen: Vec<ToolId>,
) {
    let (caller, function_hash) = (permissions.caller, permissions.function_hash);
    let not_chosen = permissions.targets.iter();
    let not_chosen = not_chosen.filter(|target| !chosen.contains(&target.tool_id));
    let (CallTargets::One, Some(&preferred)) = (call_targets, chosen.first()) else {
        let denied = not_chosen.map(|target| target.tool_id).collect();
        let setting = tools.set_bridged_call_permissions(caller, function_hash, chosen, denied);
        return setting.await.unwrap();
    };
    // Choosing the one that answers takes no permission from the others.
    let undecided = not_chosen.filter(|target| target.permission.is_none());
    let denied = undecided.map(|target| target.tool_id).collect();
    tools
        .set_bridged_call_permissions(caller, function_hash, chosen, denied)
        .await
        .unwrap();
    tools
        .set_preferred_bridged_call_target(caller, function_hash, preferred)
        .await
        .unwrap();
}

async fn page(device: &Device, tool_id: ToolId, marta: &Arc<Marta>) -> Page {
    let tool = device.tools.compiled_tool(tool_id).await.unwrap();
    let marta = marta.clone();
    Page {
        tool,
        marta,
        allowed_for_now: Mutex::default(),
    }
}

fn output_of(tool_id: ToolId, name: &str, output: Value) -> Value {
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
    assert_eq!(
        page.call_all_named("items", &json!({})).await,
        Ok(json!([]))
    );
    assert_eq!(page.call_one_named("items", &json!({})).await, nobody());

    let compra = list_with(&device, "Compra", "pa").await;
    let viatge = list_with(&device, "Viatge", "mapa").await;
    marta.will_say(Says::Only(vec![compra, viatge]));
    let from_compra = output_of(compra, "Compra", json!({ "items": ["pa"] }));
    let from_viatge = output_of(viatge, "Viatge", json!({ "items": ["mapa"] }));
    let both = Ok(json!([from_compra, from_viatge]));
    assert_eq!(page.call_all_named("items", &json!({})).await, both);

    let [permissions] = &marta.take_permissions_asked()[..] else {
        panic!("she is asked once");
    };
    assert_eq!(permissions.caller_name, "Resum");
    assert!(
        permissions
            .targets
            .iter()
            .all(|target| target.permission.is_none())
    );
    assert_eq!(page.call_all_named("items", &json!({})).await, both);
    assert_eq!(marta.take_permissions_asked(), []);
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
    let from_viatge = Ok(json!({ "items": ["mapa"] }));
    assert_eq!(page.call_one_named("items", &json!({})).await, from_viatge);
    assert_eq!(page.call_one_named("items", &json!({})).await, from_viatge);
    assert_eq!(marta.take_permissions_asked().len(), 2);
    let all = page.call_all_named("items", &json!({})).await.unwrap();
    assert_eq!(all.as_array().unwrap().len(), 2);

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
    let (caller, function_hash) = (permissions.caller, permissions.function_hash);
    let denying = device.tools.set_bridged_call_permissions(
        caller,
        function_hash,
        vec![viatge],
        vec![compra],
    );
    denying.await.unwrap();
    let all = page.call_all_named("items", &json!({})).await.unwrap();
    assert_eq!(all.as_array().unwrap().len(), 1);
    let not_granted = device
        .tools
        .set_preferred_bridged_call_target(caller, function_hash, compra);
    assert!(matches!(
        not_granted.await,
        Err(ToolsRuntimeError::Refused(_))
    ));
    let both = vec![compra, viatge];
    let granting =
        device
            .tools
            .set_bridged_call_permissions(caller, function_hash, both, Vec::new());
    granting.await.unwrap();

    device.tools.uninstall(viatge).await.unwrap();
    marta.will_say(Says::Nothing);
    assert_eq!(page.call_one_named("items", &json!({})).await, nobody());
    marta.will_say(Says::Only(vec![compra]));
    let from_compra = Ok(json!({ "items": ["pa"] }));
    assert_eq!(page.call_one_named("items", &json!({})).await, from_compra);
    device.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_call_to_one_tool_alone_asks_about_it_and_leaves_the_others_as_they_were() {
    let device = Device::new(&MemRelay::default()).await;
    let marta = Marta::at(&device);
    let summary = device.create(summary_of_items()).await;
    let compra = list_with(&device, "Compra", "pa").await;
    let page = page(&device, summary, &marta).await;
    marta.will_say(Says::Only(vec![compra]));
    let from_compra = Ok(json!({ "items": ["pa"] }));
    assert_eq!(page.call_one_named("items", &json!({})).await, from_compra);
    marta.take_permissions_asked();

    let viatge = list_with(&device, "Viatge", "mapa").await;
    marta.will_say(Says::Only(vec![compra, viatge]));
    let from_viatge = Ok(json!({ "items": ["mapa"] }));
    assert_eq!(page.call_only(viatge, "items").await, from_viatge);
    assert_eq!(page.call_only(viatge, "items").await, from_viatge);
    assert_eq!(marta.take_permissions_asked().len(), 1);
    assert_eq!(
        page.call_one_named("items", &json!({})).await,
        from_compra,
        "still the preferred one"
    );

    let rebost = list_with(&device, "Rebost", "oli").await;
    marta.will_say(Says::Only(vec![compra, viatge]));
    assert_eq!(page.call_only(rebost, "items").await, nobody());
    assert_eq!(page.call_only(rebost, "items").await, nobody());
    assert_eq!(marta.take_permissions_asked().len(), 1);
    assert_eq!(page.call_only(summary, "items").await, nobody());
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
    marta.take_permissions_asked();
    marta.will_say(Says::Only(vec![compra]));
    let answers = page.call_all_named("items", &json!({})).await.unwrap();
    assert_eq!(answers.as_array().unwrap().len(), 1);
    let permissions: Vec<_> = marta.take_permissions_asked()[0]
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
    let permissions_of_calls = marta.take_permissions_asked();
    let denied = Some(Permission::Denied);
    assert_eq!(permissions_of_calls[0].targets[0].permission, denied);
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
    let counted = json!({ "count": 1 });
    assert_eq!(answer, Ok(counted));
    let callers: Vec<_> = marta
        .take_permissions_asked()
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
        return ctx.callOne('ping', {});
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

    let written = read_items(&device, compra).await;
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

    assert_eq!(read_items(&device, compra).await.len(), 1);
    let last_asked = marta.asked.lock().unwrap().pop().unwrap();
    let to_confirm = DecisionNeeded::Confirmation {
        title: "rename".to_string(),
        target: compra,
        target_name: "Compra".to_string(),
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
    assert!(read_items(&device, compra).await.is_empty());
    device.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn code_that_catches_what_the_person_has_to_decide_publishes_nothing() {
    let device = Device::new(&MemRelay::default()).await;
    let marta = Marta::at(&device);
    let pantry = list_with(&device, "Rebost", "oli").await;
    let adds = definition("add", json!({ "destructiveHint": false }));
    let adds_what_is_missing = "export function call({ text }, ctx) {
        let there = [];
        try { there = ctx.callOne('items', {}).items; } catch { }
        if (!there.includes(text)) ctx.createOperation(ctx.topic('items'), 'add-item', { text });
        return {};
    }";
    let compra = shopping_list()
        .external_function("items", &reads("items"))
        .function("add", &adds, adds_what_is_missing);
    let compra = device.create(compra).await;
    let recipes = TestTool::new().external_function("add", &adds);
    let recipes = device.create(recipes).await;
    let page = page(&device, recipes, &marta).await;

    marta.will_say(Says::Only(vec![compra]));
    marta.will_say(Says::Only(vec![pantry]));
    let added = page.call_one_named("add", &json!({ "text": "oli" })).await;
    added.unwrap();
    assert!(read_items(&device, compra).await.is_empty());
    device.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn what_is_allowed_only_this_time_is_asked_again_once_the_tool_is_opened_again() {
    let device = Device::new(&MemRelay::default()).await;
    let marta = Marta::at(&device);
    let summary = device.create(summary_of_items()).await;
    let compra = list_with(&device, "Compra", "pa").await;
    let page = page(&device, summary, &marta).await;
    marta.will_say(Says::OnlyThisTime(vec![compra]));
    let from_compra = Ok(json!([output_of(
        compra,
        "Compra",
        json!({ "items": ["pa"] })
    )]));

    assert_eq!(page.call_all_named("items", &json!({})).await, from_compra);
    assert_eq!(page.call_all_named("items", &json!({})).await, from_compra);
    assert_eq!(marta.take_permissions_asked().len(), 1);
    let kept = device
        .tools
        .bridged_call_permissions(summary)
        .await
        .unwrap();
    assert!(kept.iter().all(|call| {
        call.targets
            .iter()
            .all(|target| target.permission.is_none())
    }));

    let reopened = self::page(&device, summary, &marta).await;
    marta.will_say(Says::OnlyThisTime(vec![compra]));
    assert_eq!(
        reopened.call_all_named("items", &json!({})).await,
        from_compra
    );
    assert_eq!(marta.take_permissions_asked().len(), 1);
    device.close().await;
}
