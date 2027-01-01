use serde_json::{Value, json};
use tool::{ToolId, api::OwnCodeCall};

use crate::{
    BridgedCallError, PersonsDecisions,
    testing::{Device, MemRelay, shopping_list},
};

/// Adds one more than there are, after a while in which another could too.
const COUNTS_AND_ADDS: &str = "export function mutate(input, ctx) {
    const topic = ctx.topic('items');
    const count = ctx.allLogsForTopic(topic).reduce((sum, log) => sum + log.length, 0);
    for (let i = 0; i < 300000; i += 1);
    ctx.createOperation(topic, 'add-item', { text: `${count + 1}` });
    return count + 1;
}";

const TEXTS: &str = "export function query(input, ctx) {
    const topic = ctx.topic('items');
    return ctx.allLogsForTopic(topic)
        .flatMap(log => ctx.getLog(topic, log.logId, 0, log.length))
        .map(op => op.payload.text);
}";

async fn run(device: &Device, tool: ToolId, call: OwnCodeCall) -> Result<Value, BridgedCallError> {
    let nothing_decided = PersonsDecisions::default();
    device
        .tools
        .run_own_code(tool, call, &nothing_decided)
        .await
}

fn count_and_add() -> OwnCodeCall {
    OwnCodeCall::Mutate {
        name: "count-and-add".to_string(),
        input: json!({}),
        files: vec![],
    }
}

fn texts() -> OwnCodeCall {
    OwnCodeCall::Query {
        name: "texts".to_string(),
        input: json!({}),
        followed_as: None,
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn what_a_mutation_read_is_still_so_when_it_writes() {
    let relay = MemRelay::default();
    let device = Device::new(&relay).await;
    let list = shopping_list()
        .query("texts", TEXTS)
        .mutation("count-and-add", COUNTS_AND_ADDS);
    let list = device.create(list).await;
    device.tools.open(list).await.unwrap();

    let at_once = (0..8).map(|_| run(&device, list, count_and_add()));
    for done in futures::future::join_all(at_once).await {
        done.unwrap();
    }

    let answered = run(&device, list, texts()).await.unwrap();
    let expected: Vec<String> = (1..=8).map(|count| count.to_string()).collect();
    assert_eq!(answered["output"], json!(expected));
}

#[tokio::test(flavor = "multi_thread")]
async fn only_an_open_tool_runs_its_code() {
    let relay = MemRelay::default();
    let device = Device::new(&relay).await;
    let list = device.create(shopping_list().query("texts", TEXTS)).await;
    device.tools.close(list).await;
    let refused = run(&device, list, texts()).await.unwrap_err();
    assert!(refused.to_string().contains("is not open"), "{refused}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tool_closed_halfway_publishes_all_its_mutation_wrote() {
    let relay = MemRelay::default();
    let device = Device::new(&relay).await;
    let adds_many = "export function mutate(input, ctx) {
        for (let i = 0; i < 40; i += 1)
            ctx.createOperation(ctx.topic('items'), 'add-item', { text: `${i}` });
        return null;
    }";
    let list = shopping_list()
        .query("texts", TEXTS)
        .mutation("count-and-add", adds_many);
    let list = device.create(list).await;
    device.tools.open(list).await.unwrap();

    let (written, ()) = tokio::join!(run(&device, list, count_and_add()), async {
        tokio::time::sleep(std::time::Duration::from_millis(30)).await;
        device.tools.close(list).await;
    });
    written.unwrap();

    device.tools.open(list).await.unwrap();
    let answered = run(&device, list, texts()).await.unwrap();
    assert_eq!(answered["output"].as_array().unwrap().len(), 40);
}

#[tokio::test(flavor = "multi_thread")]
async fn what_the_tool_does_not_have_is_named() {
    let relay = MemRelay::default();
    let device = Device::new(&relay).await;
    let list = device.create(shopping_list()).await;
    device.tools.open(list).await.unwrap();
    let missing = run(&device, list, count_and_add()).await.unwrap_err();
    assert_eq!(
        missing.to_string(),
        "this tool has no mutations/count-and-add/"
    );
}
