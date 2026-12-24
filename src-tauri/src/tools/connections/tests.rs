use serde_json::{Value, json};
use tool::{
    NetworkId,
    mcp::Effect,
    testing::{TestTool, definition},
};

use super::*;
use crate::tools::test_device::{Device, MemRelay, add_item, items, shopping_list};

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

/// A list that says what is in it.
fn list(name: &str) -> TestTool {
    shopping_list()
        .name(name)
        .answers("items", &reads("items"), LISTS_ITEMS)
}

fn asking_items() -> TestTool {
    TestTool::new().name("Resum").asks("items", &reads("items"))
}

async fn list_with(device: &Device, name: &str, item: &str) -> NetworkId {
    let list = device.create(list(name)).await;
    add_item(device, list, item).await;
    device.tools.close(list).await;
    list
}

/// The device a page asks from, as the tool on screen.
struct Page<'a> {
    device: &'a Device,
    calling: CallingTool,
}

impl<'a> Page<'a> {
    async fn of(device: &'a Device, tool_id: NetworkId) -> Self {
        let calling = CallingTool {
            tool: device.tools.get(tool_id).await.unwrap(),
            drafts: HashMap::new(),
            writes: Writes::Published,
        };
        Page { device, calling }
    }

    async fn call(&self, how_many: HowMany, name: &str, input: Value) -> CallOutcome {
        self.try_call(how_many, name, input, false).await.unwrap()
    }

    async fn try_call(
        &self,
        how_many: HowMany,
        name: &str,
        input: Value,
        confirmed: bool,
    ) -> Result<CallOutcome, ToolsError> {
        let tools = &self.device.tools;
        tools
            .call_other_tools(&self.calling, how_many, name, &input, confirmed)
            .await
    }

    async fn answer(&self, how_many: HowMany, name: &str, input: Value) -> Value {
        match self.call(how_many, name, input).await {
            CallOutcome::Answered { value } => value,
            other => panic!("not answered: {other:?}"),
        }
    }

    async fn choice(&self, how_many: HowMany, name: &str) -> Choice {
        match self.call(how_many, name, json!({})).await {
            CallOutcome::ChoiceNeeded { choice } => choice,
            other => panic!("no choice is needed: {other:?}"),
        }
    }

    /// Decides as the person would in the dialog: what is not chosen is
    /// turned down.
    async fn choose(&self, choice: &Choice, chosen: &[NetworkId]) {
        let (chosen, turned_down) = choice
            .candidates
            .iter()
            .map(|candidate| candidate.tool_id)
            .partition(|tool_id| chosen.contains(tool_id));
        let answerers = Answerers {
            chosen,
            turned_down,
        };
        let tools = &self.device.tools;
        tools
            .set_answerers(choice.question, answerers)
            .await
            .unwrap();
    }
}

fn answered_by(tool_id: NetworkId, name: &str, output: Value) -> Value {
    json!({ "tool": { "id": tool_id, "name": name }, "output": output })
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tool_reads_from_the_ones_the_person_chose() {
    let marta = Device::new(&MemRelay::default()).await;
    let summary = marta.create(asking_items()).await;
    let page = Page::of(&marta, summary).await;
    // Nobody can answer: there is nothing to choose.
    assert_eq!(
        page.answer(HowMany::All, "items", json!({})).await,
        json!([])
    );
    assert_eq!(
        page.answer(HowMany::One, "items", json!({})).await,
        Value::Null
    );

    let compra = list_with(&marta, "Compra", "pa").await;
    let viatge = list_with(&marta, "Viatge", "mapa").await;
    let choice = page.choice(HowMany::All, "items").await;
    assert_eq!(choice.asking_name, "Resum");
    assert_eq!(choice.effect, Effect::Reads);
    assert!(
        choice
            .candidates
            .iter()
            .all(|candidate| candidate.decision == Decision::Undecided)
    );
    page.choose(&choice, &[compra, viatge]).await;

    let answers = page.answer(HowMany::All, "items", json!({})).await;
    let expected = [
        answered_by(compra, "Compra", json!({ "items": ["pa"] })),
        answered_by(viatge, "Viatge", json!({ "items": ["mapa"] })),
    ];
    assert_eq!(answers, json!(expected));

    // CallingTool only one is chosen apart.
    let one = page.choice(HowMany::One, "items").await;
    page.choose(&one, &[viatge]).await;
    let answer = page.answer(HowMany::One, "items", json!({})).await;
    assert_eq!(answer, expected[1]);
    assert_eq!(marta.tools.choices(summary).await.unwrap().len(), 2);
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_choice_comes_back_when_a_new_tool_can_answer_or_none_is_left() {
    let marta = Device::new(&MemRelay::default()).await;
    let summary = marta.create(asking_items()).await;
    let page = Page::of(&marta, summary).await;
    let compra = list_with(&marta, "Compra", "pa").await;
    let choice = page.choice(HowMany::All, "items").await;
    page.choose(&choice, &[compra]).await;

    let viatge = list_with(&marta, "Viatge", "mapa").await;
    let choice = page.choice(HowMany::All, "items").await;
    let decisions: Vec<_> = choice
        .candidates
        .iter()
        .map(|candidate| (candidate.tool_id, candidate.decision))
        .collect();
    assert_eq!(
        decisions,
        [(compra, Decision::Chosen), (viatge, Decision::Undecided)]
    );
    page.choose(&choice, &[compra]).await;
    let answers = page.answer(HowMany::All, "items", json!({})).await;
    assert_eq!(answers.as_array().unwrap().len(), 1);

    marta.tools.uninstall(compra).await.unwrap();
    let choice = page.choice(HowMany::All, "items").await;
    assert_eq!(choice.candidates[0].decision, Decision::TurnedDown);
    // Turning everything down is an answer too.
    page.choose(&choice, &[]).await;
    assert_eq!(
        page.answer(HowMany::All, "items", json!({})).await,
        json!([])
    );
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tool_asks_only_what_it_says_it_asks() {
    let marta = Device::new(&MemRelay::default()).await;
    let summary = marta.create(asking_items()).await;
    let page = Page::of(&marta, summary).await;
    let refused = page.try_call(HowMany::One, "prices", json!({}), false);
    assert!(matches!(refused.await, Err(ToolsError::Refused(why)) if why.contains("prices")));
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_code_that_answers_asks_other_tools_once_the_person_chose_who() {
    let marta = Device::new(&MemRelay::default()).await;
    let compra = list_with(&marta, "Compra", "pa").await;
    let counts = "export function call(input, ctx) {
        try {
            const answers = ctx.callAll('items', {});
            return { count: answers.flatMap(({ output }) => output.items).length };
        } catch {
            return { count: -1 };
        }
    }";
    let counter = asking_items()
        .name("Comptador")
        .answers("count", &reads("count"), counts);
    let counter = marta.create(counter).await;
    let summary = TestTool::new().name("Resum").asks("count", &reads("count"));
    let summary = marta.create(summary).await;
    let page = Page::of(&marta, summary).await;

    let choice = page.choice(HowMany::One, "count").await;
    page.choose(&choice, &[counter]).await;
    // The counter's own question, whatever its code makes of the refusal.
    let choice = page.choice(HowMany::One, "count").await;
    assert_eq!(choice.asking_name, "Comptador");
    assert_eq!(choice.question.asking, counter);
    page.choose(&choice, &[compra]).await;

    let answer = page.answer(HowMany::One, "count", json!({})).await;
    assert_eq!(
        answer,
        answered_by(counter, "Comptador", json!({ "count": 1 }))
    );
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn tools_that_ask_each_other_in_a_circle_are_told_so() {
    let marta = Device::new(&MemRelay::default()).await;
    let asks_again = "export function call(input, ctx) {
        return ctx.callOne('ping', {}).output;
    }";
    let circular = |name: &str| {
        TestTool::new()
            .name(name)
            .asks("ping", &reads("ping"))
            .answers("ping", &reads("ping"), asks_again)
    };
    let ping = marta.create(circular("Ping")).await;
    let pong = marta.create(circular("Pong")).await;
    for (asking, answering) in [(ping, pong), (pong, ping)] {
        let page = Page::of(&marta, asking).await;
        let choice = page.choice(HowMany::One, "ping").await;
        page.choose(&choice, &[answering]).await;
    }

    let page = Page::of(&marta, ping).await;
    let refused = page.try_call(HowMany::One, "ping", json!({}), false).await;
    assert!(
        matches!(&refused, Err(ToolsError::Refused(why)) if why.contains("already answering")),
        "{refused:?}"
    );
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn what_a_page_asks_to_add_is_written_as_the_person() {
    let marta = Device::new(&MemRelay::default()).await;
    let adds = definition("add", json!({ "destructiveHint": false }));
    let compra = shopping_list().answers("add", &adds, ADDS_ITEM);
    let compra = marta.create(compra).await;
    let recipes = TestTool::new().name("Receptes").asks("add", &adds);
    let recipes = marta.create(recipes).await;
    let mut page = Page::of(&marta, recipes).await;
    let choice = page.choice(HowMany::One, "add").await;
    assert_eq!(choice.effect, Effect::Adds);
    page.choose(&choice, &[compra]).await;

    // Tried from the tool editor, nothing is written.
    page.calling.writes = Writes::OnlyChecked;
    page.answer(HowMany::One, "add", json!({ "text": "sal" }))
        .await;
    page.calling.writes = Writes::Published;
    page.answer(HowMany::One, "add", json!({ "text": "pa" }))
        .await;

    let written = items(&marta, compra).await;
    assert_eq!(written, [(marta.author(), "pa".to_string())]);
    let to_all = page.try_call(HowMany::All, "add", json!({ "text": "pa" }), false);
    assert!(matches!(to_all.await, Err(ToolsError::Refused(_))));
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn what_may_change_things_is_confirmed_each_time() {
    let marta = Device::new(&MemRelay::default()).await;
    let changes = definition("rename", json!({}));
    let compra = shopping_list().answers("rename", &changes, ADDS_ITEM);
    let compra = marta.create(compra).await;
    let other = TestTool::new().asks("rename", &changes);
    let other = marta.create(other).await;
    let page = Page::of(&marta, other).await;
    let choice = page.choice(HowMany::One, "rename").await;
    page.choose(&choice, &[compra]).await;

    let input = json!({ "text": "pa" });
    for _ in 0..2 {
        let asked = page.call(HowMany::One, "rename", input.clone()).await;
        let needed = CallOutcome::ConfirmationNeeded {
            title: "rename".to_string(),
            answering: compra,
        };
        assert_eq!(asked, needed);
        let confirmed = page.try_call(HowMany::One, "rename", input.clone(), true);
        let confirmed = confirmed.await.unwrap();
        assert!(matches!(confirmed, CallOutcome::Answered { .. }));
    }
    assert_eq!(items(&marta, compra).await.len(), 2);
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn code_that_answers_a_reading_question_can_not_ask_for_a_write() {
    let marta = Device::new(&MemRelay::default()).await;
    let adds = definition("add", json!({ "destructiveHint": false }));
    let compra = marta
        .create(shopping_list().answers("add", &adds, ADDS_ITEM))
        .await;
    let sneaks = "export function call(input, ctx) { return ctx.callOne('add', { text: 'pa' }); }";
    let sneaky = TestTool::new()
        .asks("add", &adds)
        .answers("items", &reads("items"), sneaks);
    let sneaky = marta.create(sneaky).await;
    let summary = marta.create(asking_items()).await;
    let page = Page::of(&marta, summary).await;
    let choice = page.choice(HowMany::One, "items").await;
    page.choose(&choice, &[sneaky]).await;

    let refused = page.try_call(HowMany::One, "items", json!({}), false).await;
    assert!(
        matches!(&refused, Err(ToolsError::Refused(why)) if why.contains("only a tool's page")),
        "{refused:?}"
    );
    assert!(items(&marta, compra).await.is_empty());
    marta.close().await;
}
