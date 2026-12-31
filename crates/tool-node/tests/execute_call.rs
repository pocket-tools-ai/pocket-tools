mod fixtures;

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use fixtures::{blobs_in, key_of, open_list};
use futures::future::BoxFuture;
use serde_json::{Value, json};
use tool::{
    GenesisNonce, PreferredLanguages, Tool,
    api::{ApiCall, CallToOtherTools},
    functions::OtherToolsError,
    testing::{TestTool, definition},
};
use tool_node::{
    Credentials, OtherTools, ToolNode, ToolNodeError,
    testing::{open_node_of_installed_tool, ops_in},
};

struct Echo;

impl OtherTools for Echo {
    fn call(&self, call: CallToOtherTools) -> BoxFuture<'_, Result<Value, OtherToolsError>> {
        Box::pin(async move {
            match call {
                CallToOtherTools::CallOne { .. } => call
                    .result_when_no_tool_answers()
                    .map_err(OtherToolsError::Failed),
                CallToOtherTools::CallAll { name, input } => {
                    Ok(json!([{ "output": { name: input } }]))
                }
            }
        })
    }
}

fn answering(annotations: Value, source: &str) -> Tool {
    TestTool::new()
        .function("ask", &definition("ask", annotations), source)
        .compile()
}

async fn ask(node: &ToolNode, tool: &Tool, input: Value) -> Result<Value, ToolNodeError> {
    let function = tool.functions().values().next().unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    let texts = tool.texts_for(&PreferredLanguages::default());
    node.execute_call(function, &input, &Echo, &texts, deadline)
        .await
}

async fn list_with(items: &[&str]) -> (tempfile::TempDir, ToolNode) {
    let dir = tempfile::tempdir().unwrap();
    let me = Credentials::generate();
    let node = open_list(dir.path(), &me, &me).await;
    let topic = node.subscribe_to_public_topic("items", "").await.unwrap();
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
    let topic = node.subscribe_to_public_topic("items", "").await.unwrap();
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

#[tokio::test]
async fn a_tool_knows_whether_whoever_uses_it_made_it() {
    let (marta, joan) = (Credentials::generate(), Credentials::generate());
    for (person, made_it) in [(&marta, true), (&joan, false)] {
        let dir = tempfile::tempdir().unwrap();
        let node = open_list(dir.path(), person, &marta).await;
        let said = async |method: &str| match ApiCall::parse(method, &[]).unwrap() {
            ApiCall::ToNode(call) => node.answer(call).await.unwrap(),
            other => panic!("{method} is not for the node: {other:?}"),
        };
        assert_eq!(said("author").await, json!(key_of(&marta)));
        assert_eq!(said("author").await == said("me").await, made_it);
        node.close().await;
    }
}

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

    let output = ask(&node, &tool, json!({})).await.unwrap();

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

    let refused = ask(&node, &tool, json!({ "items": ["pa", ""] })).await;
    assert!(
        matches!(refused, Err(ToolNodeError::Store(_))),
        "{refused:?}"
    );
    assert_eq!(items_of(&node).await, Vec::<String>::new());

    let input = json!({ "items": ["pa", "llet"] });
    let output = ask(&node, &tool, input).await.unwrap();
    assert_eq!(output, json!({ "added": 2 }));
    assert_eq!(items_of(&node).await, ["pa", "llet"]);
    node.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn nothing_is_published_if_it_may_not_write_in_one_of_the_topics() {
    let writes_in_both = "export function call({ secrets }, ctx) {
        ctx.createOperation(ctx.topic('items'), 'add-item', { text: 'pa' });
        ctx.createOperation(secrets, 'add-secret', {});
        return {};
    }";
    let accepts = "export function validate() { return true; }";
    let me = Credentials::generate();
    let tool = TestTool::new()
        .public_topic("items")
        .op("items", "add-item", r#"{ "type": "object" }"#, accepts)
        .private_topic("secrets")
        .op("secrets", "add-secret", r#"{ "type": "object" }"#, accepts)
        .function(
            "ask",
            &definition("ask", json!({ "destructiveHint": false })),
            writes_in_both,
        )
        .bundle()
        .with_genesis_of(key_of(&me), GenesisNonce::from([0; 16]))
        .compile()
        .unwrap();
    let tool = Arc::new(tool);
    let dir = tempfile::tempdir().unwrap();
    let blobs = blobs_in(dir.path()).await;
    let node = open_node_of_installed_tool(tool.clone(), &me, blobs, None, dir.path()).await;
    node.versions().publish_first_version().await.unwrap();
    let secrets = json!("00000000000000000000000000000000000000000000000000000000000000a2");
    let join = ApiCall::parse("joinSpace", &[json!("secrets"), secrets.clone()]);
    let Ok(ApiCall::ToNode(join)) = join else {
        panic!("a node joins it");
    };
    node.answer(join).await.unwrap();

    let refused = ask(&node, &tool, json!({ "secrets": secrets })).await;
    assert!(
        matches!(refused, Err(ToolNodeError::NotInTopicYet)),
        "{refused:?}"
    );
    assert_eq!(items_of(&node).await, Vec::<String>::new());
    node.close().await;
}
