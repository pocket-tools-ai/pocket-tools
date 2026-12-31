use serde_json::json;
use tool::{
    PreferredLanguages,
    api::CallToOtherTools,
    testing::{TestTool, definition},
};

use crate::{
    BridgedCallError, CallingTool, DecisionNeeded,
    testing::{Device, MemRelay},
};

fn english() -> PreferredLanguages {
    ["en-GB", "ca"].into_iter().collect()
}

fn songbook() -> TestTool {
    let events = definition("events", json!({ "readOnlyHint": true }));
    TestTool::new()
        .file(
            "manifest.json",
            json!({
                "name": "Cançoner",
                "icon": "icon.svg",
                "language": "ca",
                "httpRequestDomains": { "lrclib.net": "trobar la lletra" },
                "translations": { "en": {
                    "name": "Songbook",
                    "httpRequestPurposes": { "lrclib.net": "find the lyrics" }
                } }
            })
            .to_string(),
        )
        .file(
            "translations/ca.json",
            r#"{ "messages": { "new_song": "Cançó nova: {title}" }, "functionTitles": { "events": "Els dies" } }"#,
        )
        .file(
            "translations/en.json",
            r#"{ "messages": { "new_song": "New song: {title}" }, "functionTitles": { "events": "The days" } }"#,
        )
        .external_function("events", &events)
        .public_topic("songs")
        .op(
            "songs",
            "add-song",
            r#"{ "type": "object" }"#,
            "export function validate() { return true; }",
        )
        .notify(
            "songs",
            "add-song",
            "export function notify(op, ctx) { return { title: ctx.language, body: ctx.translate('new_song', op.payload) }; }",
        )
}

fn calendar() -> TestTool {
    let events = definition("events", json!({ "readOnlyHint": true }));
    let source = "export function call() { return {}; }";
    TestTool::new()
        .name("Calendari")
        .function("events", &events, source)
}

#[tokio::test(flavor = "multi_thread")]
async fn what_is_said_of_a_tool_is_in_the_language_it_has_for_the_person() {
    let marta = Device::new(&MemRelay::default()).await;
    let songbook = marta.create(songbook()).await;
    marta.create(calendar()).await;
    let named = async || {
        let info = marta.tools.tool_info(songbook).await.unwrap();
        let purpose = info.http_request_domains[0].purpose.to_string();
        (info.manifest.unwrap().name, purpose)
    };
    let asked = async || {
        let tool = marta.tools.compiled_tool(songbook).await.unwrap();
        let calling = CallingTool::from_page(&marta.tools, tool, Vec::new(), Vec::new(), None);
        let call = CallToOtherTools::CallAll {
            name: "events".to_string(),
            input: json!({}),
        };
        match calling.call(call).await {
            Err(BridgedCallError::DecisionNeeded(needed)) => match *needed {
                DecisionNeeded::Permissions { permissions, .. } => {
                    (permissions.caller_name, permissions.title)
                }
                DecisionNeeded::Confirmation { .. } => panic!("nothing to confirm"),
            },
            other => panic!("she was not asked: {other:?}"),
        }
    };
    let both = |one: &str, other: &str| (one.to_string(), other.to_string());

    assert_eq!(named().await, both("Cançoner", "trobar la lletra"));
    assert_eq!(asked().await, both("Cançoner", "Els dies"));

    marta.tools.set_preferred_languages(english());

    assert_eq!(named().await, both("Songbook", "find the lyrics"));
    assert_eq!(asked().await, both("Songbook", "The days"));
    let installed = marta.tools.installed_tools().await;
    assert!(installed.iter().any(|tool| {
        tool.manifest
            .as_ref()
            .is_some_and(|manifest| manifest.name == "Songbook")
    }));
    let texts = marta.tools.tool_texts(songbook, &english()).await.unwrap();
    assert_eq!((texts.name.as_str(), texts.messages.len()), ("Songbook", 1));
    marta.close().await;
}
