use std::{collections::VecDeque, sync::Mutex, time::Duration};

use serde_json::{Value, json};
use tool::{
    ToolId,
    api::{Base64, InputFile, OwnCodeCall},
    testing::{TestTool, definition},
};

use super::*;
use crate::{
    ToolEvent, ToolEventKind, ToolsRuntimeError,
    personal_space::Permission,
    testing::{Device, MemRelay, add_item, read_items, shopping_list},
};

fn reads(name: &str) -> Value {
    definition(name, json!({ "readOnlyHint": true }))
}

fn adds() -> Value {
    definition("add", json!({ "destructiveHint": false }))
}

const LISTS_ITEMS: &str = "export function query(input, ctx) {
    const topic = ctx.topic('items');
    const items = ctx.allLogsForTopic(topic)
        .flatMap(log => ctx.getLog(topic, log.logId, 0, log.length))
        .map(op => op.payload.text);
    return { items };
}";

const ADDS_ITEM: &str = "export function mutate({ text }, ctx) {
    ctx.createOperation(ctx.topic('items'), 'add-item', { text });
    return {};
}";

fn list(name: &str) -> TestTool {
    shopping_list()
        .name(name)
        .query_for_other_tools("items", &reads("items"), LISTS_ITEMS)
}

/// Of the page: each asks other tools what its input says.
const ASKS_ONE: &str = "export function query({ input, tool }, ctx) {
    return ctx.queryTool('it', input, tool ? { tool } : undefined);
}";
const ASKS_ALL: &str =
    "export function query({ input }, ctx) { return ctx.queryTools('it', input); }";
const CHANGES_ONE: &str =
    "export function mutate({ input }, ctx) { return ctx.mutateTool('it', input); }";

/// Whose page reads, in another tool or in all, what `definition` says.
fn page_that_reads(definition: &Value) -> TestTool {
    TestTool::new()
        .query("one", ASKS_ONE)
        .external_query("queries/one", "it", definition)
        .query("all", ASKS_ALL)
        .external_query("queries/all", "it", definition)
}

fn page_that_changes(definition: &Value) -> TestTool {
    TestTool::new()
        .mutation("change", CHANGES_ONE)
        .external_mutation("mutations/change", "it", definition)
}

fn summary_of_items() -> TestTool {
    page_that_reads(&reads("items")).name("Resum")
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
    tool_id: ToolId,
    marta: Arc<Marta>,
    allowed_for_now: Mutex<Vec<AllowedForNow>>,
}

impl Page {
    async fn run(&self, call: OwnCodeCall) -> Result<Value, String> {
        let marta = &self.marta;
        let mut decisions = PersonsDecisions {
            allowed_for_now: self.allowed_for_now.lock().unwrap().clone(),
            ..PersonsDecisions::default()
        };
        loop {
            let running = marta
                .tools
                .run_own_code(self.tool_id, call.clone(), &decisions);
            let needed = match running.await {
                Ok(value) => return Ok(value),
                Err(BridgedCallError::Failed(why)) => return Err(why),
                Err(BridgedCallError::DecisionNeeded(needed)) => *needed,
            };
            marta.asked.lock().unwrap().push(needed.clone());
            let says = marta.will_say.lock().unwrap().pop_front();
            let says = says.unwrap_or_else(|| panic!("nobody expected {needed:?}"));
            let (permissions, call_targets) = match needed {
                DecisionNeeded::Confirmation { change, .. } => match says {
                    Says::Yes => {
                        decisions.confirmed.push(change);
                        continue;
                    }
                    Says::No => return Err("she did not allow it".to_string()),
                    _ => panic!("that is no answer to {change:?}"),
                },
                DecisionNeeded::Permissions {
                    permissions,
                    call_targets,
                    ..
                } => (permissions, call_targets),
            };
            let (caller, definition_hash) = (permissions.caller, permissions.definition_hash);
            match says {
                Says::Only(chosen) => {
                    choose(&marta.tools, &permissions, call_targets, chosen).await;
                }
                Says::Nothing => decisions.left_undecided.push(UndecidedCall {
                    caller,
                    definition_hash,
                    call_targets,
                }),
                Says::OnlyThisTime(targets) => {
                    let allowed = AllowedForNow {
                        caller,
                        definition_hash,
                        call_targets,
                        targets,
                    };
                    self.allowed_for_now.lock().unwrap().push(allowed.clone());
                    decisions.allowed_for_now.push(allowed);
                }
                Says::Yes | Says::No => panic!("that is no answer to {permissions:?}"),
            }
        }
    }

    async fn query(&self, name: &str, input: Value) -> Result<Value, String> {
        let answered = self.run(OwnCodeCall::Query {
            name: name.to_string(),
            input,
            followed_as: None,
        });
        Ok(answered.await?["output"].take())
    }

    async fn mutate(&self, name: &str, input: Value) -> Result<Value, String> {
        self.run(OwnCodeCall::Mutate {
            name: name.to_string(),
            input,
            files: Vec::new(),
        })
        .await
    }

    async fn ask_one(&self) -> Result<Value, String> {
        self.query("one", json!({ "input": {} })).await
    }

    async fn ask_only(&self, tool: ToolId) -> Result<Value, String> {
        self.query("one", json!({ "input": {}, "tool": tool }))
            .await
    }

    async fn ask_all(&self) -> Result<Value, String> {
        self.query("all", json!({ "input": {} })).await
    }

    async fn change(&self, input: &Value) -> Result<Value, String> {
        self.mutate("change", json!({ "input": input })).await
    }
}

async fn choose(
    tools: &ToolsRuntime,
    permissions: &BridgedCallPermissions,
    call_targets: CallTargets,
    chosen: Vec<ToolId>,
) {
    let (caller, definition_hash) = (permissions.caller, permissions.definition_hash);
    let not_chosen = permissions.targets.iter();
    let not_chosen = not_chosen.filter(|target| !chosen.contains(&target.tool_id));
    let (CallTargets::One, Some(&preferred)) = (call_targets, chosen.first()) else {
        let denied = not_chosen.map(|target| target.tool_id).collect();
        let setting = tools.set_bridged_call_permissions(caller, definition_hash, chosen, denied);
        return setting.await.unwrap();
    };
    // Choosing the one that answers takes no permission from the others.
    let undecided = not_chosen.filter(|target| target.permission.is_none());
    let denied = undecided.map(|target| target.tool_id).collect();
    tools
        .set_bridged_call_permissions(caller, definition_hash, chosen, denied)
        .await
        .unwrap();
    tools
        .set_preferred_bridged_call_target(caller, definition_hash, preferred)
        .await
        .unwrap();
}

async fn page(device: &Device, tool_id: ToolId, marta: &Arc<Marta>) -> Page {
    device.tools.open(tool_id).await.unwrap();
    Page {
        tool_id,
        marta: marta.clone(),
        allowed_for_now: Mutex::default(),
    }
}

fn output_of(tool_id: ToolId, name: &str, output: Value) -> Value {
    json!({ "tool": { "id": tool_id, "name": name }, "output": output })
}

fn nobody() -> Result<Value, String> {
    Err("the tool's code threw: no other tool answers this".to_string())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tool_reads_from_the_ones_the_person_grants() {
    let device = Device::new(&MemRelay::default()).await;
    let marta = Marta::at(&device);
    let summary = device.create(summary_of_items()).await;
    let page = page(&device, summary, &marta).await;
    assert_eq!(page.ask_all().await, Ok(json!([])));
    assert_eq!(page.ask_one().await, nobody());

    let compra = list_with(&device, "Compra", "pa").await;
    let viatge = list_with(&device, "Viatge", "mapa").await;
    marta.will_say(Says::Only(vec![compra, viatge]));
    let from_compra = output_of(compra, "Compra", json!({ "items": ["pa"] }));
    let from_viatge = output_of(viatge, "Viatge", json!({ "items": ["mapa"] }));
    let both = Ok(json!([from_compra, from_viatge]));
    assert_eq!(page.ask_all().await, both);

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
    assert_eq!(page.ask_all().await, both);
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
    page.ask_all().await.unwrap();

    marta.will_say(Says::Only(vec![viatge]));
    let from_viatge = Ok(json!({ "items": ["mapa"] }));
    assert_eq!(page.ask_one().await, from_viatge);
    assert_eq!(page.ask_one().await, from_viatge);
    assert_eq!(marta.take_permissions_asked().len(), 2);
    let all = page.ask_all().await.unwrap();
    assert_eq!(all.as_array().unwrap().len(), 2);

    let [permissions] = &device
        .tools
        .bridged_call_permissions(summary)
        .await
        .unwrap()[..]
    else {
        panic!("it reads one thing of others");
    };
    let is_granted = |target: &permissions::Target| target.permission == Some(Permission::Granted);
    assert!(permissions.targets.iter().all(is_granted));
    assert_eq!(permissions.preferred, Some(viatge));
    let (caller, definition_hash) = (permissions.caller, permissions.definition_hash);
    let denying = device.tools.set_bridged_call_permissions(
        caller,
        definition_hash,
        vec![viatge],
        vec![compra],
    );
    denying.await.unwrap();
    let all = page.ask_all().await.unwrap();
    assert_eq!(all.as_array().unwrap().len(), 1);
    let not_granted =
        device
            .tools
            .set_preferred_bridged_call_target(caller, definition_hash, compra);
    assert!(matches!(
        not_granted.await,
        Err(ToolsRuntimeError::Refused(_))
    ));
    let both = vec![compra, viatge];
    let granting =
        device
            .tools
            .set_bridged_call_permissions(caller, definition_hash, both, Vec::new());
    granting.await.unwrap();

    device.tools.uninstall(viatge).await.unwrap();
    marta.will_say(Says::Nothing);
    assert_eq!(page.ask_one().await, nobody());
    marta.will_say(Says::Only(vec![compra]));
    let from_compra = Ok(json!({ "items": ["pa"] }));
    assert_eq!(page.ask_one().await, from_compra);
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
    assert_eq!(page.ask_one().await, from_compra);
    marta.take_permissions_asked();

    let viatge = list_with(&device, "Viatge", "mapa").await;
    marta.will_say(Says::Only(vec![compra, viatge]));
    let from_viatge = Ok(json!({ "items": ["mapa"] }));
    assert_eq!(page.ask_only(viatge).await, from_viatge);
    assert_eq!(page.ask_only(viatge).await, from_viatge);
    assert_eq!(marta.take_permissions_asked().len(), 1);
    assert_eq!(page.ask_one().await, from_compra, "still the preferred one");

    let rebost = list_with(&device, "Rebost", "oli").await;
    marta.will_say(Says::Only(vec![compra, viatge]));
    assert_eq!(page.ask_only(rebost).await, nobody());
    assert_eq!(page.ask_only(rebost).await, nobody());
    assert_eq!(marta.take_permissions_asked().len(), 1);
    assert_eq!(page.ask_only(summary).await, nobody());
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
    page.ask_all().await.unwrap();

    let viatge = list_with(&device, "Viatge", "mapa").await;
    marta.take_permissions_asked();
    marta.will_say(Says::Only(vec![compra]));
    let answers = page.ask_all().await.unwrap();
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
    assert_eq!(page.ask_all().await, Ok(json!([])));
    let permissions_of_calls = marta.take_permissions_asked();
    let denied = Some(Permission::Denied);
    assert_eq!(permissions_of_calls[0].targets[0].permission, denied);
    assert_eq!(page.ask_all().await, Ok(json!([])));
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
    assert_eq!(page.ask_all().await, Ok(json!([])));
    marta.will_say(Says::Nothing);
    assert_eq!(page.ask_one().await, nobody());
    marta.will_say(Says::Only(vec![compra]));
    assert!(page.ask_all().await.is_ok());
    device.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tool_that_answers_calls_others_and_waits_for_the_person() {
    let device = Device::new(&MemRelay::default()).await;
    let marta = Marta::at(&device);
    let compra = list_with(&device, "Compra", "pa").await;
    let counts = "export function query(input, ctx) {
        const answers = ctx.queryTools('items', {});
        return { count: answers.flatMap(({ output }) => output.items).length };
    }";
    let counter = TestTool::new()
        .name("Comptador")
        .query_for_other_tools("count", &reads("count"), counts)
        .external_query("queries/count", "items", &reads("items"));
    let counter = device.create(counter).await;
    let summary = page_that_reads(&reads("count")).name("Resum");
    let summary = device.create(summary).await;
    let page = page(&device, summary, &marta).await;

    marta.will_say(Says::Only(vec![counter]));
    marta.will_say(Says::Only(vec![compra]));
    let answer = page.ask_one().await;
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
    let calls_again = "export function query(input, ctx) { return ctx.queryTool('ping', {}); }";
    let circular = |name: &str| {
        page_that_reads(&reads("ping"))
            .name(name)
            .query_for_other_tools("ping", &reads("ping"), calls_again)
            .external_query("queries/ping", "ping", &reads("ping"))
    };
    let ping = device.create(circular("Ping")).await;
    let pong = device.create(circular("Pong")).await;

    marta.will_say(Says::Only(vec![pong]));
    marta.will_say(Says::Only(vec![ping]));
    let page = page(&device, ping, &marta).await;
    let refused = page.ask_one().await.unwrap_err();
    assert!(
        refused.contains("too many tools call each other"),
        "{refused}"
    );
    device.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn what_a_page_adds_is_written_as_the_person() {
    let device = Device::new(&MemRelay::default()).await;
    let marta = Marta::at(&device);
    let adds = adds();
    let compra = shopping_list().mutation_for_other_tools("add", &adds, ADDS_ITEM);
    let compra = device.create(compra).await;
    let recipes = page_that_changes(&adds).name("Receptes");
    let recipes = device.create(recipes).await;
    let page = page(&device, recipes, &marta).await;
    marta.will_say(Says::Only(vec![compra]));

    page.change(&json!({ "text": "pa" })).await.unwrap();

    let written = read_items(&device, compra).await;
    assert_eq!(written, [(device.author(), "pa".to_string())]);
    device.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn what_may_change_things_is_confirmed_each_time() {
    let device = Device::new(&MemRelay::default()).await;
    let marta = Marta::at(&device);
    let changes = definition("rename", json!({}));
    let compra = shopping_list().mutation_for_other_tools("rename", &changes, ADDS_ITEM);
    let compra = device.create(compra).await;
    let other = device.create(page_that_changes(&changes)).await;
    let page = page(&device, other, &marta).await;
    let input = json!({ "text": "pa" });

    marta.will_say(Says::Only(vec![compra]));
    marta.will_say(Says::Yes);
    page.change(&input).await.unwrap();
    marta.will_say(Says::No);
    page.change(&input).await.unwrap_err();

    assert_eq!(read_items(&device, compra).await.len(), 1);
    let last_asked = marta.asked.lock().unwrap().pop().unwrap();
    let DecisionNeeded::Confirmation {
        title,
        change,
        target_name,
    } = last_asked
    else {
        panic!("she confirms it");
    };
    assert_eq!(
        (title.as_str(), change.target, target_name.as_str()),
        ("rename", compra, "Compra")
    );
    device.close().await;
}

/// Writes in its own tool and, with `text`, in the list.
const WRITES_IN_BOTH: &str = "export function mutate({ text, fails, catches }, ctx) {
    const diary = ctx.topic('items');
    ctx.createOperation(diary, 'add-item', { text: 'before' });
    try {
        ctx.mutateTool('add', { text });
    } catch (error) {
        if (!catches) throw error;
    }
    if (fails) throw new Error('changed its mind');
    const inTheList = ctx.queryTool('items', {}).items;
    ctx.createOperation(diary, 'add-item', { text: `after ${inTheList.join()}` });
    return inTheList;
}";

fn diary_beside_a_list() -> TestTool {
    shopping_list()
        .name("Diari")
        .mutation("both", WRITES_IN_BOTH)
        .external_mutation("mutations/both", "add", &adds())
        .external_query("mutations/both", "items", &reads("items"))
}

/// Sorted.
async fn texts_in(device: &Device, tool: ToolId) -> Vec<String> {
    let items = read_items(device, tool).await;
    items.into_iter().map(|(_, text)| text).collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_mutation_writes_in_two_tools_or_in_none() {
    let device = Device::new(&MemRelay::default()).await;
    let marta = Marta::at(&device);
    let compra = list("Compra").mutation_for_other_tools("add", &adds(), ADDS_ITEM);
    let compra = device.create(compra).await;
    let diary = device.create(diary_beside_a_list()).await;
    let page = page(&device, diary, &marta).await;
    marta.will_say(Says::Only(vec![compra]));
    marta.will_say(Says::Only(vec![compra]));

    let failing = json!({ "text": "vi", "fails": true });
    page.mutate("both", failing).await.unwrap_err();
    // The list refuses it, and it gives up.
    page.mutate("both", json!({ "text": " " }))
        .await
        .unwrap_err();
    assert!(texts_in(&device, compra).await.is_empty());
    assert!(texts_in(&device, diary).await.is_empty());

    let written = page.mutate("both", json!({ "text": "pa" })).await;
    assert_eq!(written, Ok(json!(["pa"])), "it reads what it wrote");
    assert_eq!(texts_in(&device, compra).await, ["pa"]);
    assert_eq!(texts_in(&device, diary).await, ["after pa", "before"]);

    let goes_on = json!({ "text": " ", "catches": true });
    page.mutate("both", goes_on).await.unwrap();
    assert_eq!(texts_in(&device, compra).await, ["pa"]);
    assert_eq!(
        texts_in(&device, diary).await,
        ["after pa", "after pa", "before", "before"]
    );
    device.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tool_called_back_reads_and_writes_beside_what_it_wrote_first() {
    let device = Device::new(&MemRelay::default()).await;
    let marta = Marta::at(&device);
    let back = definition("add-back", json!({ "destructiveHint": false }));
    let calls_back = "export function mutate({ text }, ctx) {
        ctx.createOperation(ctx.topic('items'), 'add-item', { text });
        return ctx.mutateTool('back', { text: `${text} too` });
    }";
    let counts_and_adds = "export function mutate({ text }, ctx) {
        const topic = ctx.topic('items');
        ctx.createOperation(topic, 'add-item', { text });
        return { count: ctx.allLogsForTopic(topic).reduce((sum, log) => sum + log.length, 0) };
    }";
    let compra = shopping_list()
        .mutation_for_other_tools("add", &adds(), calls_back)
        .external_mutation("mutations/add", "back", &back);
    let compra = device.create(compra).await;
    let starts = "export function mutate(input, ctx) {
        ctx.createOperation(ctx.topic('items'), 'add-item', { text: 'first' });
        return ctx.mutateTool('add', { text: 'pa' });
    }";
    let diary = shopping_list()
        .name("Diari")
        .mutation("start", starts)
        .external_mutation("mutations/start", "add", &adds())
        .mutation_for_other_tools("add-back", &back, counts_and_adds);
    let diary = device.create(diary).await;
    let page = page(&device, diary, &marta).await;
    marta.will_say(Says::Only(vec![compra]));
    marta.will_say(Says::Only(vec![diary]));

    let written = page.mutate("start", json!({})).await;

    assert_eq!(written, Ok(json!({ "count": 2 })));
    assert_eq!(texts_in(&device, compra).await, ["pa"]);
    assert_eq!(texts_in(&device, diary).await, ["first", "pa too"]);
    device.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn code_that_catches_what_the_person_has_to_decide_publishes_nothing() {
    let device = Device::new(&MemRelay::default()).await;
    let marta = Marta::at(&device);
    let pantry = list_with(&device, "Rebost", "oli").await;
    let adds_what_is_missing = "export function mutate({ text }, ctx) {
        let there = [];
        try { there = ctx.queryTool('items', {}).items; } catch { }
        if (!there.includes(text)) ctx.createOperation(ctx.topic('items'), 'add-item', { text });
        return {};
    }";
    let compra = shopping_list()
        .mutation_for_other_tools("add", &adds(), adds_what_is_missing)
        .external_query("mutations/add", "items", &reads("items"));
    let compra = device.create(compra).await;
    let recipes = device.create(page_that_changes(&adds())).await;
    let page = page(&device, recipes, &marta).await;

    marta.will_say(Says::Only(vec![compra]));
    marta.will_say(Says::Only(vec![pantry]));
    page.change(&json!({ "text": "oli" })).await.unwrap();
    assert!(read_items(&device, compra).await.is_empty());
    device.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn what_runs_again_once_she_decides_starts_a_private_topic_only_once() {
    let device = Device::new(&MemRelay::default()).await;
    let marta = Marta::at(&device);
    let compra = shopping_list().mutation_for_other_tools("add", &adds(), ADDS_ITEM);
    let compra = device.create(compra).await;
    let starts = "export function mutate(input, ctx) {
        ctx.createSpace('secrets');
        return ctx.mutateTool('add', { text: 'pa' });
    }";
    let diary = shopping_list()
        .name("Diari")
        .private_topic("secrets")
        .mutation("start", starts)
        .external_mutation("mutations/start", "add", &adds());
    let diary = device.create(diary).await;
    let page = page(&device, diary, &marta).await;
    marta.will_say(Says::Only(vec![compra]));

    page.mutate("start", json!({})).await.unwrap();

    let node = device.tools.node_of_open_tool(diary).await.unwrap();
    assert_eq!(node.list_topics().unwrap().len(), 1);
    assert_eq!(texts_in(&device, compra).await, ["pa"]);
    drop(node);
    device.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_goes_only_to_who_it_is_given() {
    let device = Device::new(&MemRelay::default()).await;
    let marta = Marta::at(&device);
    let keep = definition("keep", json!({ "destructiveHint": false }));
    let keeps = "export function mutate({ photo }, ctx) {
        return { hash: ctx.storeBlob(photo, { topic: ctx.topic('items') }) };
    }";
    let album = shopping_list().mutation_for_other_tools("keep", &keep, keeps);
    let album = device.create(album).await;
    let sends = "export function mutate({ made }, ctx) {
        return ctx.mutateTool('keep', { photo: made ?? { $file: 0 } });
    }";
    let diary =
        shopping_list()
            .mutation("send", sends)
            .external_mutation("mutations/send", "keep", &keep);
    let diary = device.create(diary).await;
    let page = page(&device, diary, &marta).await;
    marta.will_say(Says::Only(vec![album]));
    let send = async |input: Value| {
        page.run(OwnCodeCall::Mutate {
            name: "send".to_string(),
            input,
            files: vec![InputFile {
                bytes: Base64(b"a photo".to_vec()),
                mime: "image/png".to_string(),
            }],
        })
        .await
    };

    let kept = send(json!({ "made": { "$file": 0 } })).await.unwrap();
    assert!(kept["hash"].is_string());
    let refused = send(json!({})).await.unwrap_err();
    assert!(refused.contains("was not given"), "{refused}");
    device.close().await;
}

async fn outdated(
    events: &mut tokio::sync::mpsc::UnboundedReceiver<ToolEvent>,
    within: Duration,
) -> bool {
    let heard = async {
        while let Some(event) = events.recv().await {
            if let ToolEventKind::FollowedQueryOutdated { followed_as } = event.kind {
                assert_eq!(followed_as, "1");
                return;
            }
        }
    };
    tokio::time::timeout(within, heard).await.is_ok()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_followed_query_is_told_when_what_it_read_in_another_tool_changes() {
    let device = Device::new(&MemRelay::default()).await;
    let marta = Marta::at(&device);
    let compra = list_with(&device, "Compra", "pa").await;
    let other = list_with(&device, "Viatge", "mapa").await;
    let summary = device.create(summary_of_items()).await;
    let page = page(&device, summary, &marta).await;
    marta.will_say(Says::Only(vec![compra]));
    page.ask_all().await.unwrap();
    let follow = || OwnCodeCall::Query {
        name: "all".to_string(),
        input: json!({ "input": {} }),
        followed_as: Some("1".to_string()),
    };
    let mut events = device.take_tool_events();
    let (soon, a_while) = (Duration::from_secs(10), Duration::from_millis(500));

    let answered = page.run(follow()).await.unwrap();
    assert_eq!(
        answered["reads"],
        json!([]),
        "what other tools read is not told"
    );
    while events.try_recv().is_ok() {}
    add_item(&device, other, "guia").await;
    assert!(!outdated(&mut events, a_while).await);
    add_item(&device, compra, "vi").await;
    assert!(outdated(&mut events, soon).await);

    page.run(follow()).await.unwrap();
    assert!(device.tools.is_kept_open(compra).await);
    assert!(!device.tools.is_kept_open(other).await);
    device.tools.uninstall(compra).await.unwrap();
    assert!(outdated(&mut events, soon).await);

    let unfollow = OwnCodeCall::UnfollowQuery {
        followed_as: "1".to_string(),
    };
    page.run(unfollow).await.unwrap();
    while events.try_recv().is_ok() {}
    device.tools.uninstall(other).await.unwrap();
    assert!(!outdated(&mut events, a_while).await);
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

    assert_eq!(page.ask_all().await, from_compra);
    assert_eq!(page.ask_all().await, from_compra);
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
    assert_eq!(reopened.ask_all().await, from_compra);
    assert_eq!(marta.take_permissions_asked().len(), 1);
    device.close().await;
}
