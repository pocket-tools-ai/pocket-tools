mod fixtures;

use fixtures::open_list;
use futures::future::BoxFuture;
use serde_json::{Value, json};
use tool::{
    Tool,
    testing::{TestTool, definition},
};
use tool_node::{BridgedCalls, Credentials, ToolNode, ToolNodeError, Writes, testing::ops_in};
use tool_store::OtherToolsCall;

/// Every other tool answers what it was called with.
struct Echo;

impl BridgedCalls for Echo {
    fn answer(&self, call: OtherToolsCall) -> BoxFuture<'_, Result<Value, String>> {
        Box::pin(async move {
            match call {
                OtherToolsCall::CallOne { .. } => call.answered_by_nobody(),
                OtherToolsCall::CallAll { name, input } => {
                    Ok(json!([{ "output": { name: input } }]))
                }
            }
        })
    }
}

fn answering(annotations: Value, source: &str) -> Tool {
    TestTool::new()
        .exposes("ask", &definition("ask", annotations), source)
        .compile()
}

async fn ask(
    node: &ToolNode,
    tool: &Tool,
    input: Value,
    writes: Writes,
) -> Result<Value, ToolNodeError> {
    let definition = tool.exposed().values().next().unwrap();
    node.answer_bridged_call(definition, &input, &Echo, writes)
        .await
}

async fn list_with(items: &[&str]) -> (tempfile::TempDir, ToolNode) {
    let dir = tempfile::tempdir().unwrap();
    let me = Credentials::generate();
    let node = open_list(dir.path(), &me, &me).await;
    let topic = node.topic("items", "").await.unwrap();
    for item in items {
        let payload = json!({ "text": item });
        topic
            .publish("add-item", payload, Vec::new())
            .await
            .unwrap();
    }
    (dir, node)
}

async fn items_of(node: &ToolNode) -> Vec<String> {
    let topic = node.topic("items", "").await.unwrap();
    let ops = ops_in(node, topic.id());
    ops.iter()
        .map(|op| op.written.payload["text"].as_str().unwrap().to_string())
        .collect()
}

const ADDS: &str = "export function call({ items }, ctx) {
    const topic = ctx.topic('items');
    for (const text of items) ctx.createOperation(topic, 'add-item', { text });
    return { added: items.length };
}";

#[tokio::test(flavor = "multi_thread")]
async fn the_code_reads_the_tools_data_and_asks_other_tools() {
    let (_dir, node) = list_with(&["pa", "llet"]).await;
    let tool = answering(
        json!({ "readOnlyHint": true }),
        "export function call(input, ctx) {
            const topic = ctx.topic('items');
            const items = ctx.allLogsForTopic(topic)
                .flatMap(log => ctx.getLog(topic, log.logId, 0, log.length))
                .filter(op => op.author === ctx.me())
                .map(op => op.payload.text);
            return { items, others: ctx.callAll('prices', { of: items.length }) };
        }",
    );

    let output = ask(&node, &tool, json!({}), Writes::Published)
        .await
        .unwrap();

    assert_eq!(
        output,
        json!({ "items": ["pa", "llet"], "others": [{ "output": { "prices": { "of": 2 } } }] })
    );
    node.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn what_the_code_writes_is_published_all_or_none() {
    let (_dir, node) = list_with(&[]).await;
    let tool = answering(json!({ "destructiveHint": false }), ADDS);

    let refused = ask(
        &node,
        &tool,
        json!({ "items": ["pa", ""] }),
        Writes::Published,
    )
    .await;
    assert!(
        matches!(refused, Err(ToolNodeError::Node(_))),
        "{refused:?}"
    );
    assert_eq!(items_of(&node).await, Vec::<String>::new());

    let input = json!({ "items": ["pa", "llet"] });
    let output = ask(&node, &tool, input, Writes::Published).await.unwrap();
    assert_eq!(output, json!({ "added": 2 }));
    assert_eq!(items_of(&node).await, ["pa", "llet"]);
    node.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn what_is_only_tried_is_checked_and_not_written() {
    let (_dir, node) = list_with(&[]).await;
    let tool = answering(json!({ "destructiveHint": false }), ADDS);

    let tried = ask(
        &node,
        &tool,
        json!({ "items": ["pa"] }),
        Writes::OnlyChecked,
    )
    .await;
    assert_eq!(tried.unwrap(), json!({ "added": 1 }));
    let refused = ask(&node, &tool, json!({ "items": [""] }), Writes::OnlyChecked).await;
    assert!(
        matches!(refused, Err(ToolNodeError::Node(_))),
        "{refused:?}"
    );
    assert_eq!(items_of(&node).await, Vec::<String>::new());
    node.close().await;
}
