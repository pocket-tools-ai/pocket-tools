mod fixtures;

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use fixtures::{blobs_in, key_of};
use serde_json::{Value, json};
use tool::{
    GenesisNonce, PreferredLanguages,
    api::{Base64, InputFile},
    testing::TestTool,
};
use tool_node::{
    Credentials, ToolNode, ToolNodeError,
    testing::{open_node_of_installed_tool, ops_in},
};

const NOT_EMPTY: &str = "export function validate(op) { return op.payload.text !== ''; }";
const OF_AN_ITEM: &str = "export function validate(op, ctx) {
    return ctx.get(op.payload.item).type === 'add-item';
}";
const ANY: &str = "export function validate() { return true; }";
const OBJECT: &str = r#"{ "type": "object" }"#;

/// Reads `[type, payload]` of every operation.
const READS_ALL: &str = "
const all = (ctx, topic) => ctx.allLogsForTopic(topic)
    .flatMap(log => ctx.getLog(topic, log.logId, 0, log.length))
    .map(op => [op.type, op.payload]);
";

async fn open(code: TestTool) -> (tempfile::TempDir, ToolNode) {
    let me = Credentials::generate();
    let tool = code
        .public_topic("items")
        .op("items", "add-item", OBJECT, NOT_EMPTY)
        .op("items", "tick", OBJECT, OF_AN_ITEM)
        .public_topic("history")
        .op("history", "note", OBJECT, ANY)
        .private_topic("secrets")
        .op("secrets", "add-secret", OBJECT, ANY)
        .query(
            "all",
            format!("{READS_ALL} export function query({{ of }}, ctx) {{ return all(ctx, ctx.topic(of)); }}"),
        )
        .bundle()
        .with_genesis_of(key_of(&me), GenesisNonce::from([0; 16]))
        .compile()
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let blobs = blobs_in(dir.path()).await;
    let node = open_node_of_installed_tool(Arc::new(tool), &me, blobs, None, dir.path()).await;
    node.versions().publish_first_version().await.unwrap();
    (dir, node)
}

fn soon() -> Instant {
    Instant::now() + Duration::from_secs(5)
}

async fn all_of(node: &ToolNode, topic_type: &str) -> Value {
    let texts = node.tool().texts_for(&PreferredLanguages::default());
    let input = json!({ "of": topic_type });
    let answer = node.run_query("all", &input, &texts, soon()).await;
    answer.unwrap().output
}

async fn mutate(node: &ToolNode, input: Value) -> Result<Value, ToolNodeError> {
    mutate_with(node, input, &[]).await
}

async fn mutate_with(
    node: &ToolNode,
    input: Value,
    files: &[InputFile],
) -> Result<Value, ToolNodeError> {
    let texts = node.tool().texts_for(&PreferredLanguages::default());
    node.run_mutation("change", &input, files, &texts, soon())
        .await
}

#[tokio::test(flavor = "multi_thread")]
async fn it_reads_what_it_wrote_and_names_it_by_the_hash_it_ends_up_with() {
    let source = format!(
        "{READS_ALL} export function mutate(input, ctx) {{
            const items = ctx.topic('items');
            const added = ctx.createOperation(items, 'add-item', {{ text: 'pa' }});
            ctx.createOperation(items, 'tick', {{ item: added.hash }});
            ctx.createOperation(ctx.topic('history'), 'note', {{ about: added.hash }});
            return {{ added: added.hash, author: added.author === ctx.me(), read: all(ctx, items) }};
        }}"
    );
    let (_dir, node) = open(TestTool::new().mutation("change", source)).await;

    let output = mutate(&node, json!({})).await.unwrap();

    let items = node.subscribe_to_public_topic("items", "").await.unwrap();
    let hash = ops_in(&node, items.id())[0].hash.to_string();
    let written = json!([["add-item", { "text": "pa" }], ["tick", { "item": hash }]]);
    assert_eq!(
        output,
        json!({ "added": hash, "author": true, "read": written })
    );
    assert_eq!(all_of(&node, "items").await, written);
    assert_eq!(
        all_of(&node, "history").await,
        json!([["note", { "about": hash }]])
    );
    node.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn nothing_is_published_in_any_topic_if_it_fails() {
    let source = "export function mutate({ text }, ctx) {
        ctx.createOperation(ctx.topic('history'), 'note', {});
        ctx.createOperation(ctx.topic('items'), 'add-item', { text });
        if (text === 'throw') throw new Error('changed its mind');
        return null;
    }";
    let (_dir, node) = open(TestTool::new().mutation("change", source)).await;

    for refused in ["", "throw"] {
        let failed = mutate(&node, json!({ "text": refused })).await;
        assert!(
            matches!(failed, Err(ToolNodeError::OwnCode(_))),
            "{failed:?}"
        );
    }
    assert_eq!(all_of(&node, "history").await, json!([]));
    assert_eq!(all_of(&node, "items").await, json!([]));

    mutate(&node, json!({ "text": "pa" })).await.unwrap();
    assert_eq!(all_of(&node, "history").await, json!([["note", {}]]));
    node.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn nobody_sees_what_it_wrote_until_it_returns() {
    let source = "export function mutate(input, ctx) {
        ctx.createOperation(ctx.topic('items'), 'add-item', { text: 'pa' });
        for (let i = 0; i < 6000000; i += 1);
        return null;
    }";
    let (_dir, node) = open(TestTool::new().mutation("change", source)).await;
    let node = Arc::new(node);

    let running = tokio::spawn({
        let node = node.clone();
        async move { mutate(&node, json!({})).await }
    });
    let mut reads_meanwhile = 0;
    while !running.is_finished() {
        let read = all_of(&node, "items").await;
        if !running.is_finished() && read == json!([]) {
            reads_meanwhile += 1;
        }
    }
    running.await.unwrap().unwrap();
    assert!(reads_meanwhile > 0, "a query never ran beside it");
    assert_eq!(
        all_of(&node, "items").await,
        json!([["add-item", { "text": "pa" }]])
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn it_starts_a_private_topic_and_writes_in_it() {
    let source = "export function mutate(input, ctx) {
        const secrets = ctx.createSpace('secrets');
        ctx.createOperation(secrets, 'add-secret', { of: ctx.getMembers(secrets).length });
        return secrets;
    }";
    let (_dir, node) = open(TestTool::new().mutation("change", source)).await;

    let secrets = mutate(&node, json!({})).await.unwrap();

    let secrets = secrets.as_str().unwrap().parse().unwrap();
    let written = ops_in(&node, secrets);
    let written: Vec<_> = written.iter().map(|op| &op.written).collect();
    assert_eq!(written.len(), 1);
    assert_eq!(written[0].payload, json!({ "of": 1 }));
    node.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_operation_carries_a_file_of_the_input() {
    let source = "export function mutate({ photo }, ctx) {
        const items = ctx.topic('items');
        const hash = ctx.storeBlob(photo, { topic: items });
        return ctx.createOperation(items, 'add-item', { text: 'pa' }, { blobs: [hash] }).blobs;
    }";
    let (_dir, node) = open(TestTool::new().mutation("change", source)).await;
    let photo = InputFile {
        bytes: Base64(b"a photo".to_vec()),
        mime: "image/png".to_string(),
    };

    let blobs = mutate_with(&node, json!({ "photo": { "$file": 0 } }), &[photo])
        .await
        .unwrap();

    let hash = blobs[0].as_str().unwrap().parse().unwrap();
    let shown = node.read_blob(&hash).await.unwrap().unwrap();
    assert_eq!(
        (shown.bytes, shown.mime.as_deref()),
        (b"a photo".to_vec(), Some("image/png"))
    );
    node.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn what_the_tool_does_not_have_is_named() {
    let (_dir, node) = open(TestTool::new()).await;
    let missing = mutate(&node, json!({})).await.unwrap_err();
    assert_eq!(
        missing.to_string(),
        "this tool has no mutations/change/index.js"
    );
    node.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn it_writes_a_thousand_operations_at_once_and_no_more() {
    let source = "export function mutate({ many }, ctx) {
        const items = ctx.topic('items');
        for (let i = 0; i < many; i += 1) ctx.createOperation(items, 'add-item', { text: `${i}` });
        return null;
    }";
    let (_dir, node) = open(TestTool::new().mutation("change", source)).await;
    let texts = node.tool().texts_for(&PreferredLanguages::default());
    let write = async |many: usize| {
        let started = Instant::now();
        let deadline = started + Duration::from_secs(30);
        let input = json!({ "many": many });
        let written = node
            .run_mutation("change", &input, &[], &texts, deadline)
            .await;
        println!("{many} operations took {:?}", started.elapsed());
        written
    };

    let refused = write(1_001).await.unwrap_err();
    assert!(refused.to_string().contains("1000 operations at once"));
    assert_eq!(all_of(&node, "items").await, json!([]));
    write(1_000).await.unwrap();
    let written = all_of(&node, "items").await;
    assert_eq!(written.as_array().unwrap().len(), 1_000);
    node.close().await;
}
