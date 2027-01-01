use serde_json::json;
use tool::{
    PreferredLanguages,
    api::OwnCodeCall,
    testing::{TestTool, definition},
};

use crate::{
    BridgedCallError, DecisionNeeded, PersonsDecisions,
    testing::{Device, MemRelay},
};

fn english() -> PreferredLanguages {
    ["en-GB", "ca"].into_iter().collect()
}

const CALLS_EVENTS: &str =
    "export function query(input, ctx) { return ctx.queryTool('events', {}); }";

fn songbook() -> TestTool {
    let events = definition("events", json!({ "readOnlyHint": true }));
    TestTool::new()
        .file(
            "manifest.json",
            json!({
                "name": "Cançoner",
                "icon": "icon.svg",
                "language": "ca",
                "externalDomains": { "lrclib.net": "trobar la lletra" },
                "translations": { "en": {
                    "name": "Songbook",
                    "externalDomainPurposes": { "lrclib.net": "find the lyrics" }
                } }
            })
            .to_string(),
        )
        .file(
            "translations/ca.json",
            r#"{ "messages": { "new_song": "Cançó nova: {title}" }, "definitionTitles": { "events": "Els dies" } }"#,
        )
        .file(
            "translations/en.json",
            r#"{ "messages": { "new_song": "New song: {title}" }, "definitionTitles": { "events": "The days" } }"#,
        )
        .query("events", CALLS_EVENTS)
        .external_query("queries/events", "events", &events)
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
    let source = "export function query() { return {}; }";
    TestTool::new()
        .name("Calendari")
        .query_for_other_tools("events", &events, source)
}

#[tokio::test(flavor = "multi_thread")]
async fn what_is_said_of_a_tool_is_in_the_language_it_has_for_the_person() {
    let marta = Device::new(&MemRelay::default()).await;
    let songbook = marta.create(songbook()).await;
    marta.create(calendar()).await;
    marta.tools.open(songbook).await.unwrap();
    let named = async || {
        let info = marta.tools.tool_info(songbook).await.unwrap();
        let purpose = info.external_domains[0].purpose.to_string();
        (info.manifest.unwrap().name, purpose)
    };
    let asked = async || {
        let call = OwnCodeCall::Query {
            name: "events".to_string(),
            input: json!({}),
            followed_as: None,
        };
        let nothing_decided = PersonsDecisions::default();
        match marta
            .tools
            .run_own_code(songbook, call, &nothing_decided)
            .await
        {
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
