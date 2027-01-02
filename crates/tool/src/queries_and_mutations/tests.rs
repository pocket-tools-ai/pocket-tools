use std::{cell::RefCell, time::Duration};

use serde_json::json;

use super::*;
use crate::{
    PreferredLanguages, Tool, TopicId,
    api::{Base64, HostCall, StoreCall},
    testing::{TestTool, definition},
};

const TOPIC: &str = "00000000000000000000000000000000000000000000000000000000000000aa";

fn answer(call: NodeCall) -> Result<Value, String> {
    match call {
        NodeCall::Host(HostCall::Topic { topic_type, .. }) if topic_type == "gone" => {
            Err("no such topic".to_string())
        }
        NodeCall::Host(HostCall::Topic { .. }) => Ok(json!(TOPIC)),
        NodeCall::Host(HostCall::Me {}) => Ok(json!("joan")),
        NodeCall::Host(HostCall::GetMembers { .. }) => Ok(json!([])),
        NodeCall::Store(StoreCall::AllLogsForTopic { .. }) => Ok(json!([])),
        _ => Err("not in these tests".to_string()),
    }
}

/// Says what it was asked, and by which definition.
fn other_tools(call: CallToOtherTools, definition: &Definition) -> Result<Value, OtherToolsError> {
    match &call {
        CallToOtherTools::QueryTools { name, .. } if name == "stop" => Err(OtherToolsError::Stop),
        _ => Ok(json!([definition.title, call.input()])),
    }
}

/// Runs `work` with two seconds, in the language of `tool`.
fn with_surroundings<T>(tool: &Tool, work: impl FnOnce(Surroundings) -> T) -> T {
    let texts = tool.texts_for(&PreferredLanguages::default());
    work(Surroundings {
        own_queries: tool.queries(),
        other_tools: &other_tools,
        texts: &texts,
        deadline: Instant::now() + Duration::from_secs(2),
    })
}

fn run_query(tool: &Tool, input: Value) -> (Result<Value, CodeError>, Vec<ReadByQuery>) {
    let reads = RefCell::new(Vec::new());
    let note = |read| reads.borrow_mut().push(read);
    let output = with_surroundings(tool, |surroundings| {
        tool.queries()["ask"].execute(&input, &answer, &note, surroundings)
    });
    (output, reads.into_inner())
}

fn query(source: &str, input: Value) -> Result<Value, CodeError> {
    run_query(&TestTool::new().query("ask", source).compile(), input).0
}

fn reads_meals() -> Value {
    let mut definition = definition("ask", json!({ "readOnlyHint": true }));
    definition["inputSchema"] = json!({ "type": "object", "required": ["from"] });
    definition["outputSchema"] = json!({
        "type": "object",
        "required": ["meals"],
        "properties": { "meals": { "type": ["string", "array"] } },
    });
    definition
}

#[test]
fn a_query_says_what_it_read() {
    let source = "export function query({ of }, ctx) {
        const items = ctx.topic('items');
        ctx.allLogsForTopic(items);
        ctx.getMembers(items);
        return [of, ctx.me()];
    }";
    let tool = TestTool::new().query("ask", source).compile();
    let (output, reads) = run_query(&tool, json!({ "of": 3 }));
    let topic_id: TopicId = TOPIC.parse().unwrap();
    assert_eq!(output, Ok(json!([3, "joan"])));
    assert_eq!(
        reads,
        [
            ReadByQuery::Topic { topic_id },
            ReadByQuery::Members { topic_id }
        ]
    );
}

#[test]
fn a_query_has_no_way_to_write_or_to_leave() {
    for method in METHODS_ONLY_OF_A_MUTATION.into_iter().chain([
        "sendEphemeral",
        "httpRequest",
        "fetch",
        "mutate",
    ]) {
        let source = format!("export function query(input, ctx) {{ return typeof ctx.{method}; }}");
        assert_eq!(query(&source, json!({})), Ok(json!("undefined")));
    }
}

#[test]
fn a_refused_call_is_thrown_in_the_code() {
    let caught = "export function query(input, ctx) {
        try { ctx.topic('gone'); } catch (error) { return error.message; }
    }";
    assert_eq!(query(caught, json!({})), Ok(json!("no such topic")));
    let uncaught = "export function query(input, ctx) { return ctx.topic('gone'); }";
    let threw = SandboxError::Threw("no such topic".to_string());
    assert_eq!(query(uncaught, json!({})), Err(CodeError::Code(threw)));
}

#[test]
fn it_calls_only_what_is_beside_it() {
    let source =
        "export function query({ name }, ctx) { return ctx.queryTool(name, { from: 3 }); }";
    let meals = definition("Meals", json!({ "readOnlyHint": true }));
    let tool = TestTool::new()
        .query("ask", source)
        .external_query("queries/ask", "meals", &meals)
        .query("other", "export function query() { return null; }")
        .external_query("queries/other", "songs", &meals)
        .compile();
    let (output, _) = run_query(&tool, json!({ "name": "meals" }));
    assert_eq!(output, Ok(json!(["Meals", { "from": 3 }])));
    let (refused, _) = run_query(&tool, json!({ "name": "songs" }));
    let why = refused.unwrap_err().to_string();
    assert!(why.contains("no external-queries/songs.json"), "{why}");
    assert_eq!(tool.external_definitions().count(), 1, "it is the same one");
}

#[test]
fn what_goes_in_and_comes_out_fits_the_definition() {
    let answers = |source: &str, input: Value| {
        let tool = TestTool::new().exported_query("ask", &reads_meals(), source);
        run_query(&tool.compile(), input).0
    };
    let nothing = "export function query() { return {}; }";
    let refused = answers(nothing, json!({}));
    assert!(matches!(refused, Err(CodeError::Input(_))), "{refused:?}");
    let output = answers(nothing, json!({ "from": 3 }));
    assert!(matches!(output, Err(CodeError::Output(_))), "{output:?}");

    // Whoever asked is not shown what does not fit.
    let secret = "export function query() { return { meals: { secret: 'soup' } }; }";
    let why = answers(secret, json!({ "from": 3 }))
        .unwrap_err()
        .to_string();
    assert!(why.contains("/meals") && !why.contains("soup"), "{why}");
}

#[test]
fn code_that_catches_a_stop_is_stopped_all_the_same() {
    let source = "export function query(input, ctx) {
        try { ctx.queryTools('stop', {}); } catch { }
        return ctx.me();
    }";
    let stop = definition("stop", json!({ "readOnlyHint": true }));
    let tool = TestTool::new()
        .query("ask", source)
        .external_query("queries/ask", "stop", &stop)
        .compile();
    assert_eq!(run_query(&tool, json!({})).0, Err(CodeError::Stopped));
}

#[test]
fn the_code_has_until_the_deadline_to_return() {
    let slow = "export function query(input, ctx) { for (;;) try { ctx.me(); } catch { } }";
    let tool = TestTool::new().query("ask", slow).compile();
    let me = |_| {
        std::thread::sleep(Duration::from_millis(10));
        Ok(json!("joan"))
    };
    let deadline = Instant::now() + Duration::from_millis(50);
    let late = with_surroundings(&tool, |surroundings| {
        let surroundings = Surroundings {
            deadline,
            ..surroundings
        };
        tool.queries()["ask"].execute(&json!({}), &me, &|_| {}, surroundings)
    });
    assert_eq!(late, Err(CodeError::Code(SandboxError::OutOfTime)));
    assert!(deadline.elapsed() < Duration::from_secs(1));
}

#[test]
fn a_mutation_stores_files_of_its_input_and_bytes_of_other_tools() {
    let source = "export function mutate({ photo }, ctx) {
        return ctx.storeBlob(photo, { topic: ctx.topic('items'), mime: 'image/png' });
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
    let mutate = |input: Value| {
        with_surroundings(&tool, |surroundings| {
            tool.mutations()["add"].execute(&input, &answer, surroundings)
        })
    };

    let topic = Some(TOPIC.parse().unwrap());
    assert_eq!(
        mutate(json!({ "photo": { "$file": 1 } })),
        Ok(json!("hash"))
    );
    let bytes = BytesOfBlob::InputFile(1);
    assert_eq!(asked.take(), Some(BlobToStore { bytes, topic }));
    assert_eq!(mutate(json!({ "photo": "aGk=" })), Ok(json!("hash")));
    let bytes = BytesOfBlob::Given(InputFile {
        bytes: Base64(b"hi".to_vec()),
        mime: "image/png".to_string(),
    });
    assert_eq!(asked.take(), Some(BlobToStore { bytes, topic }));
    let why = mutate(json!({ "photo": 3 })).unwrap_err().to_string();
    assert!(why.contains("neither a file of the input"), "{why}");
}

#[test]
fn only_the_files_an_input_names_are_its() {
    let input = json!({ "photos": [{ "$file": 2 }, { "$file": 0 }], "text": "pa" });
    assert_eq!(files_named_in(&input), BTreeSet::from([0, 2]));
}

#[test]
fn a_query_says_things_in_the_language_of_the_person() {
    let source = "export function query(input, ctx) { return { said: ctx.translate('someone') }; }";
    let tool = TestTool::new()
        .file(
            "manifest.json",
            r#"{ "name": "Despeses", "icon": "icon.svg", "language": "ca", "translations": { "en": {} } }"#,
        )
        .file("translations/ca.json", r#"{ "messages": { "someone": "algú" } }"#)
        .file(
            "translations/en.json",
            r#"{ "messages": { "someone": "someone" }, "definitionTitles": { "ask": "Who" } }"#,
        )
        .exported_query("ask", &definition("ask", json!({ "readOnlyHint": true })), source)
        .compile();
    for (language, said) in [("ca", "algú"), ("en", "someone")] {
        let texts = tool.texts_for(&[language].into_iter().collect());
        let output = with_surroundings(&tool, |surroundings| {
            let surroundings = Surroundings {
                texts: &texts,
                ..surroundings
            };
            tool.queries()["ask"].execute(&json!({}), &answer, &|_| {}, surroundings)
        });
        assert_eq!(output, Ok(json!({ "said": said })));
    }
}

#[test]
fn code_calls_queries_of_its_own_tool() {
    let tool = TestTool::new()
        .query(
            "me",
            "export function query({ loud }, ctx) { return ctx.me() + (loud ? '!' : ''); }",
        )
        .query(
            "ask",
            "export function query(input, ctx) {
                return [ctx.query('me'), ctx.query('me', { loud: true })];
            }",
        )
        .compile();
    assert_eq!(run_query(&tool, json!({})).0, Ok(json!(["joan", "joan!"])));

    let (missing, circle) = (
        "export function query(input, ctx) { return ctx.query('nobody'); }",
        "export function query(input, ctx) { return ctx.query('ask'); }",
    );
    let why = query(missing, json!({})).unwrap_err().to_string();
    assert!(why.contains("has no queries/nobody/"), "{why}");
    let why = query(circle, json!({})).unwrap_err().to_string();
    assert!(why.contains("too many queries call each other"), "{why}");
}

#[test]
fn a_query_called_twice_runs_once_until_something_is_written() {
    let tool = TestTool::new()
        .query(
            "logs",
            format!(
                "export function query(input, ctx) {{ return ctx.allLogsForTopic('{TOPIC}'); }}"
            ),
        )
        .mutation(
            "change",
            "export function mutate({ writes }, ctx) {
                ctx.query('logs');
                ctx.query('logs');
                if (writes) ctx.createGroup('items', { private: true });
                ctx.query('logs');
                return null;
            }",
        )
        .compile();
    let times_read = |writes: bool| {
        let read = Cell::new(0);
        let answer_call = |call: CallOfMutation| match call {
            CallOfMutation::ToNode(NodeCall::Store(_)) => {
                read.set(read.get() + 1);
                Ok(json!([]))
            }
            _ => Ok(json!(TOPIC)),
        };
        let input = json!({ "writes": writes });
        with_surroundings(&tool, |surroundings| {
            tool.mutations()["change"].execute(&input, &answer_call, surroundings)
        })
        .unwrap();
        read.get()
    };
    assert_eq!(times_read(false), 1);
    assert_eq!(times_read(true), 2);
}

#[test]
fn what_goes_in_and_out_fits_the_definition() {
    let mut double = definition("double", json!({}));
    double["inputSchema"]["properties"] = json!({ "of": { "type": "number" } });
    double["outputSchema"] = json!({ "type": "number" });
    let source = "export function query({ of }) { return of === 3 ? 'six' : of * 2; }";
    let tool = TestTool::new()
        .query("ask", source)
        .file("queries/ask/definition.json", double.to_string())
        .compile();
    assert_eq!(run_query(&tool, json!({ "of": 2 })).0, Ok(json!(4)));
    let input = run_query(&tool, json!({ "of": "2" })).0;
    assert!(matches!(input, Err(CodeError::Input(_))), "{input:?}");
    let output = run_query(&tool, json!({ "of": 3 })).0;
    assert!(matches!(output, Err(CodeError::Output(_))), "{output:?}");
}
