mod fixtures;

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use fixtures::{blobs_in, key_of};
use futures::future::BoxFuture;
use serde_json::{Value, json};
use tool::{
    GenesisNonce, PreferredLanguages,
    api::{Base64, CallToOtherTools, InputFile},
    queries_and_mutations::{Definition, OtherToolsError},
    testing::{TestTool, definition},
};
use tool_node::{
    CodeToRun, CreationOrder, Credentials, OtherTools, ToolNode, ToolNodeError, UnpublishedWrites,
    WritesOfNode, publish_in_order,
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
        .open_topic("items")
        .op("items", "add-item", OBJECT, NOT_EMPTY)
        .op("items", "tick", OBJECT, OF_AN_ITEM)
        .open_topic("history")
        .op("history", "note", OBJECT, ANY)
        .group_topic("secrets")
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

/// Gives back what it is asked.
struct Echo;

impl OtherTools for Echo {
    fn call<'a>(
        &'a self,
        call: CallToOtherTools,
        definition: &'a Definition,
    ) -> BoxFuture<'a, Result<Value, OtherToolsError>> {
        Box::pin(async move { Ok(json!({ "asked": definition.title, "input": call.input() })) })
    }
}

async fn query(node: &ToolNode, name: &str, input: Value) -> Result<Value, ToolNodeError> {
    let texts = node.tool().texts_for(&PreferredLanguages::default());
    let code = CodeToRun {
        input: &input,
        other_tools: &Echo,
        texts: &texts,
        deadline: Instant::now() + Duration::from_secs(5),
    };
    let query = &node.tool().queries()[name];
    node.run_query(query, code, None, &|_| {}).await
}

async fn all_of(node: &ToolNode, topic_type: &str) -> Value {
    let input = json!({ "of": topic_type });
    query(node, "all", input).await.unwrap()
}

/// Publishes nothing.
async fn run_change(
    node: &ToolNode,
    writes: &UnpublishedWrites,
    input: &Value,
    files: &[InputFile],
) -> Result<Value, ToolNodeError> {
    let texts = node.tool().texts_for(&PreferredLanguages::default());
    let code = CodeToRun {
        input,
        other_tools: &Echo,
        texts: &texts,
        deadline: Instant::now() + Duration::from_secs(30),
    };
    let mutation = &node.tool().mutations()["change"];
    node.run_mutation(mutation, code, files, writes).await
}

async fn mutate(node: &ToolNode, input: Value) -> Result<Value, ToolNodeError> {
    mutate_with(node, input, &[]).await
}

async fn mutate_with(
    node: &ToolNode,
    input: Value,
    files: &[InputFile],
) -> Result<Value, ToolNodeError> {
    let writes = UnpublishedWrites::on_a_copy_of(node, CreationOrder::default())?;
    let output = run_change(node, &writes, &input, files).await?;
    let writes = &writes;
    publish_in_order(&[WritesOfNode { node, writes }], output).await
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

    let items = node.subscribe_to_open_topic("items", "").await.unwrap();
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
async fn it_writes_in_the_topic_of_what_it_has_just_written() {
    let writes_an_item_and_its_note = "export function mutate(_input, ctx) {
        const item = ctx.createOperation(ctx.topic('items'), 'add-item', { text: 'pa' }).hash;
        const notes = ctx.topic('history', `of ${item}`);
        ctx.createOperation(notes, 'note', { of: item, in: notes });
        return { item, notes };
    }";
    let reads_notes = format!(
        "{READS_ALL} export function query({{ item }}, ctx) {{
            const notes = ctx.topic('history', `of ${{item}}`);
            return {{ notes, all: all(ctx, notes) }};
        }}"
    );
    let code = TestTool::new()
        .mutation("change", writes_an_item_and_its_note)
        .query("notes", reads_notes);
    let (_dir, node) = open(code).await;
    let output = mutate(&node, json!({})).await.unwrap();

    let item = output["item"].clone();
    let found = query(&node, "notes", json!({ "item": item }))
        .await
        .unwrap();
    assert_eq!(found["notes"], output["notes"]);
    let note = json!({ "of": item, "in": output["notes"] });
    assert_eq!(found["all"], json!([["note", note]]));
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
        assert!(matches!(failed, Err(ToolNodeError::Code(_))), "{failed:?}");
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
async fn it_starts_a_private_group_and_writes_in_it() {
    let source = "export function mutate(input, ctx) {
        const secrets = ctx.createGroup('secrets', { private: true });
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
async fn code_is_given_only_the_files_its_input_names() {
    let source = "export function mutate(input, ctx) { return ctx.storeBlob({ $file: 1 }); }";
    let (_dir, node) = open(TestTool::new().mutation("change", source)).await;
    let file = InputFile {
        bytes: Base64(b"a photo".to_vec()),
        mime: "image/png".to_string(),
    };
    let files = [file.clone(), file];

    let input = json!({ "photo": { "$file": 0 } });
    mutate_with(&node, input, &files).await.unwrap_err();
    let input = json!({ "photo": { "$file": 1 } });
    mutate_with(&node, input, &files).await.unwrap();
    node.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_query_asks_other_tools_with_what_its_folder_says_of_them() {
    let reads = definition("meals", json!({ "readOnlyHint": true }));
    let source = "export function query(input, ctx) { return ctx.queryTool('planned', input); }";
    let tool = TestTool::new().query("suggested", source).external_query(
        "queries/suggested",
        "planned",
        &reads,
    );
    let (_dir, node) = open(tool).await;
    let answer = query(&node, "suggested", json!({ "day": 1 })).await;
    assert_eq!(
        answer.unwrap(),
        json!({ "asked": "meals", "input": { "day": 1 } })
    );
    node.close().await;
}

/// Starts a private group with a friend in it and a picture, and writes there.
const STARTS: &str = "export function mutate({ friend, fails }, ctx) {
    const secrets = ctx.createGroup('secrets', { private: true });
    const member = ctx.addMember(secrets, friend, 'write');
    const picture = ctx.storeBlob('Zm90bw==', { topic: secrets, mime: 'image/png' });
    ctx.createOperation(secrets, 'add-secret', { picture }, { blobs: [picture] });
    const members = ctx.getMembers(secrets).map(({ member }) => member);
    if (fails) throw new Error('changed its mind');
    return { secrets, member, members, picture, bytes: ctx.readBlob(picture) };
}";

#[tokio::test(flavor = "multi_thread")]
async fn a_private_group_its_members_and_its_blobs_wait_for_the_end() {
    let (_dir, node) = open(TestTool::new().mutation("change", STARTS)).await;
    let (_friends_dir, friends_node) = open(TestTool::new()).await;
    let friend = friends_node.key_bundle().await.unwrap();
    let topics_count = || node.list_topics().unwrap().len();
    let before = topics_count();

    let fails = json!({ "friend": friend, "fails": true });
    mutate(&node, fails).await.unwrap_err();
    assert_eq!(topics_count(), before, "nothing was started");

    let started = mutate(&node, json!({ "friend": friend })).await.unwrap();
    assert_eq!(topics_count(), before + 1);
    assert_eq!(started["bytes"], "Zm90bw==");
    let secrets = started["secrets"].as_str().unwrap().parse().unwrap();
    let members = node.get_open_topic(&secrets).unwrap().members().unwrap();
    let members: Vec<_> = members.borrow().iter().map(|it| it.member).collect();
    assert_eq!(started["members"], json!(members));
    assert_eq!(started["member"], json!(friends_node.author()));
    let written = ops_in(&node, secrets);
    assert_eq!(
        written[0].written.payload,
        json!({ "picture": started["picture"] })
    );
    assert_eq!(json!(written[0].written.blobs[0]), started["picture"]);
    let picture = node.read_blob(&written[0].written.blobs[0]).await;
    assert_eq!(picture.unwrap().unwrap().bytes, b"foto");
    node.close().await;
    friends_node.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_public_group_has_its_final_id_once_published() {
    let source = "export function mutate({ friend }, ctx) {
        const matches = ctx.createGroup('secrets', { private: false });
        ctx.addMember(matches, friend, 'write');
        const picture = ctx.storeBlob('Zm90bw==', { topic: matches, mime: 'image/png' });
        ctx.createOperation(matches, 'add-secret', { picture }, { blobs: [picture] });
        ctx.createOperation(ctx.topic('items'), 'add-item', { text: matches });
        return matches;
    }";
    let (_dir, node) = open(TestTool::new().mutation("change", source)).await;
    let friend = tool_node::author(&Credentials::generate().verifying_key());

    let matches = mutate(&node, json!({ "friend": friend })).await.unwrap();

    let id = matches.as_str().unwrap().parse().unwrap();
    let group = node.get_open_topic(&id).unwrap();
    let members = group.members().unwrap().borrow().clone();
    let mut expected = [node.author(), friend];
    expected.sort();
    assert!(members.iter().map(|member| member.member).eq(expected));
    assert_eq!(ops_in(&node, id).len(), 1);
    assert_eq!(
        all_of(&node, "items").await,
        json!([["add-item", { "text": matches }]])
    );
    node.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn members_are_judged_by_what_the_mutation_did_before() {
    let source = "export function mutate({ friend, then }, ctx) {
        const secrets = ctx.createGroup('secrets', { private: true });
        const member = ctx.addMember(secrets, friend);
        if (then === 'again') ctx.addMember(secrets, friend);
        ctx.removeMember(secrets, member);
        if (then === 'twice') ctx.removeMember(secrets, member);
        if (then === 'left') {
            ctx.removeMember(secrets, ctx.me());
            ctx.createOperation(secrets, 'add-secret', {});
        }
        if (then === 'joined') {
            const theirs = ctx.joinGroup('secrets', 'a'.repeat(64));
            ctx.createOperation(theirs, 'add-secret', {});
        }
        return ctx.getMembers(secrets).length;
    }";
    let (_dir, node) = open(TestTool::new().mutation("change", source)).await;
    let (_friends_dir, friends_node) = open(TestTool::new()).await;
    let friend = friends_node.key_bundle().await.unwrap();
    let before = node.list_topics().unwrap();

    for (then, why) in [
        ("again", "is in this group already"),
        ("twice", "is not in this group"),
        ("left", "is not in that topic yet"),
        ("joined", "is not in that topic yet"),
    ] {
        let refused = mutate(&node, json!({ "friend": friend, "then": then })).await;
        let refused = refused.unwrap_err().to_string();
        assert!(refused.contains(why), "{refused}");
    }
    assert_eq!(node.list_topics().unwrap(), before);
    let left = mutate(&node, json!({ "friend": friend })).await;
    assert_eq!(left.unwrap(), json!(1));
    node.close().await;
    friends_node.close().await;
}

const ADDS: &str = "export function mutate({ text, about }, ctx) {
    if (about) return ctx.createOperation(ctx.topic('history'), 'note', { about }).hash;
    return ctx.createOperation(ctx.topic('items'), 'add-item', { text }).hash;
}";

#[tokio::test(flavor = "multi_thread")]
async fn what_is_written_in_two_tools_is_published_in_the_order_it_was() {
    let (_list_dir, list) = open(TestTool::new().mutation("change", ADDS)).await;
    let (_diary_dir, diary) = open(TestTool::new().name("Diari").mutation("change", ADDS)).await;
    let order = CreationOrder::default();
    let of_list = UnpublishedWrites::on_a_copy_of(&list, order.clone()).unwrap();
    let of_diary = UnpublishedWrites::on_a_copy_of(&diary, order).unwrap();

    let bread = json!({ "text": "pa" });
    let added = run_change(&list, &of_list, &bread, &[]).await.unwrap();
    let about_it = json!({ "about": added });
    run_change(&diary, &of_diary, &about_it, &[]).await.unwrap();
    assert_eq!(all_of(&list, "items").await, json!([]));
    let of_both = [
        WritesOfNode {
            node: &diary,
            writes: &of_diary,
        },
        WritesOfNode {
            node: &list,
            writes: &of_list,
        },
    ];
    let published = publish_in_order(&of_both, added).await.unwrap();

    assert_eq!(
        all_of(&list, "items").await,
        json!([["add-item", { "text": "pa" }]])
    );
    assert_eq!(
        all_of(&diary, "history").await,
        json!([["note", { "about": published }]])
    );
    list.close().await;
    diary.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn what_was_written_since_a_checkpoint_can_be_taken_back() {
    let (_dir, node) = open(TestTool::new().mutation("change", ADDS)).await;
    let writes = UnpublishedWrites::on_a_copy_of(&node, CreationOrder::default()).unwrap();
    let add = async |text: &str| {
        run_change(&node, &writes, &json!({ "text": text }), &[])
            .await
            .unwrap();
    };

    add("pa").await;
    let checkpoint = writes.checkpoint().unwrap();
    add("vi").await;
    writes.go_back_to(checkpoint).unwrap();
    add("oli").await;
    let writes = &writes;
    let node = &node;
    publish_in_order(&[WritesOfNode { node, writes }], Value::Null)
        .await
        .unwrap();

    assert_eq!(
        all_of(node, "items").await,
        json!([["add-item", { "text": "pa" }], ["add-item", { "text": "oli" }]])
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn it_writes_a_thousand_operations_at_once_and_no_more() {
    let source = "export function mutate({ many }, ctx) {
        const items = ctx.topic('items');
        for (let i = 0; i < many; i += 1) ctx.createOperation(items, 'add-item', { text: `${i}` });
        return null;
    }";
    let (_dir, node) = open(TestTool::new().mutation("change", source)).await;
    let write = async |many: usize| {
        let started = Instant::now();
        let written = mutate(&node, json!({ "many": many })).await;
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
