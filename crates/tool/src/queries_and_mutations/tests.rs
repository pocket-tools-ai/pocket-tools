use std::{cell::RefCell, time::Duration};

use serde_json::json;

use super::*;
use crate::{
    PreferredLanguages, Tool, TopicId,
    api::{HostCall, StoreCall},
    testing::TestTool,
};

const TOPIC: &str = "00000000000000000000000000000000000000000000000000000000000000aa";

fn soon() -> Instant {
    Instant::now() + Duration::from_secs(2)
}

fn texts(tool: &Tool) -> ToolTexts {
    tool.texts_for(&PreferredLanguages::default())
}

fn answer(call: NodeCall) -> Result<Value, String> {
    match call {
        NodeCall::Host(HostCall::Topic { .. }) => Ok(json!(TOPIC)),
        NodeCall::Host(HostCall::Me {}) => Ok(json!("joan")),
        NodeCall::Host(HostCall::GetMembers { .. }) => Ok(json!([])),
        NodeCall::Store(StoreCall::AllLogsForTopic { .. }) => Ok(json!([])),
        _ => Err("not in these tests".to_string()),
    }
}

fn query(source: &str, input: Value) -> Result<QueryAnswer, SandboxError> {
    let tool = TestTool::new().query("ask", source).compile();
    let query = &tool.queries()["ask"];
    query.execute(&input, &answer, &texts(&tool), soon())
}

#[test]
fn a_query_says_what_it_read() {
    let source = "export function query({ of }, ctx) {
        const items = ctx.topic('items');
        ctx.allLogsForTopic(items);
        ctx.allLogsForTopic(items);
        ctx.getMembers(items);
        return [of, ctx.me()];
    }";
    let answered = query(source, json!({ "of": 3 })).unwrap();
    let topic_id: TopicId = TOPIC.parse().unwrap();
    assert_eq!(answered.output, json!([3, "joan"]));
    assert_eq!(
        answered.reads,
        [
            ReadByQuery::Topic { topic_id },
            ReadByQuery::Members { topic_id }
        ]
        .into()
    );
}

#[test]
fn a_query_has_no_way_to_write_or_to_leave() {
    for method in METHODS_ONLY_OF_A_MUTATION.into_iter().chain([
        "sendEphemeral",
        "httpRequest",
        "fetch",
        "query",
        "mutate",
    ]) {
        let source = format!("export function query(input, ctx) {{ return typeof ctx.{method}; }}");
        assert_eq!(query(&source, json!({})).unwrap().output, "undefined");
    }
}

#[test]
fn a_mutation_stores_only_the_files_it_was_given() {
    let source = "export function mutate({ photo }, ctx) {
        return ctx.storeBlob(photo, { topic: ctx.topic('items') });
    }";
    let tool = TestTool::new().mutation("add", source).compile();
    let asked = RefCell::new(None);
    let answer = |call: CallOfMutation| match call {
        CallOfMutation::StoreBlob(stored) => {
            *asked.borrow_mut() = Some(stored);
            Ok(json!("hash"))
        }
        CallOfMutation::ToNode(call) => answer(call),
    };
    let mutate =
        |input: Value| tool.mutations()["add"].execute(&input, &answer, &texts(&tool), soon());

    assert_eq!(
        mutate(json!({ "photo": { "$file": 1 } })),
        Ok(json!("hash"))
    );
    let expected = StoreInputFile {
        file: 1,
        topic: Some(TOPIC.parse().unwrap()),
    };
    assert_eq!(asked.take(), Some(expected));
    assert!(matches!(
        mutate(json!({ "photo": "bytes" })),
        Err(SandboxError::Threw(why)) if why.contains("not one of the files")
    ));
}

#[test]
fn code_that_takes_too_long_is_stopped() {
    let tool = TestTool::new()
        .query("ask", "export function query() { for (;;); }")
        .compile();
    let past = Instant::now();
    let stopped = tool.queries()["ask"].execute(&json!({}), &answer, &texts(&tool), past);
    assert_eq!(stopped, Err(SandboxError::OutOfTime));
}
