mod common;

use std::{sync::Arc, time::Duration};

use agent_gateway::{Config, RateLimit, router};
use axum::http::StatusCode;
use common::{Provider, free_coding_config, post_json, said, serve};
use serde_json::{Value, json};
use tool_editor::{Block, GatewayModel, Message, Model, ModelError, Request};

/// A gateway whose coding model is `provider`; gives the gateway's URL.
async fn gateway_coding_with(provider: &Provider) -> String {
    serve(router(free_coding_config(provider).await)).await
}

#[tokio::test]
async fn a_coding_call_is_made_with_the_gateways_key_and_model() {
    let provider = Provider::answering(vec![said(
        json!([{ "type": "text", "text": "Hola" }]),
        0,
        0,
    )]);
    let gateway = gateway_coding_with(&provider).await;

    let (status, answer) = post_json(
        &format!("{gateway}/coding/messages"),
        &json!({
            "model": "the-dearest-model",
            "max_tokens": 1_000_000,
            "stream": true,
            "system": "You change a tool.",
            "messages": [{ "role": "user", "content": "Hola" }],
        }),
    )
    .await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(answer["content"][0]["text"], "Hola");
    let call = &provider.calls()[0];
    assert_eq!(call.headers["x-api-key"], "the-secret-key");
    assert_eq!(call.headers["anthropic-version"], "2023-06-01");
    // The phone picks neither the model nor how much it may write, and
    // nothing the gateway does not know goes through.
    assert_eq!(
        call.body,
        json!({
            "model": "claude-sonnet-5-5",
            "max_tokens": 32_000,
            "cache_control": { "type": "ephemeral" },
            "system": "You change a tool.",
            "messages": [{ "role": "user", "content": "Hola" }],
        })
    );
}

#[tokio::test]
async fn only_tools_the_phone_runs_itself_reach_the_coding_model() {
    let provider = Provider::answering(vec![said(json!([]), 0, 0)]);
    let gateway = gateway_coding_with(&provider).await;
    let own = json!({ "name": "list_files", "description": "Lists files", "input_schema": { "type": "object" } });
    let call = |tools: Value| {
        let body = json!({ "messages": [{ "role": "user", "content": "Hola" }], "tools": tools });
        let url = format!("{gateway}/coding/messages");
        async move { post_json(&url, &body).await.0 }
    };

    // One the provider would run, and bill for, is not passed on.
    let searching = json!({ "type": "web_search_20250305", "name": "web_search" });
    assert_eq!(call(json!([own, searching])).await, StatusCode::BAD_REQUEST);
    assert!(provider.calls().is_empty());

    assert_eq!(call(json!([own])).await, StatusCode::OK);
    assert_eq!(provider.calls()[0].body["tools"], json!([own]));
}

#[tokio::test]
async fn the_agents_model_talks_to_the_coding_model_through_the_gateway() {
    let thinking = json!({ "type": "thinking", "thinking": "…", "signature": "abc" });
    let provider = Provider::answering(vec![
        said(
            json!([
                thinking,
                { "type": "tool_use", "id": "call-1", "name": "list_files", "input": {} },
            ]),
            0,
            0,
        ),
        (
            StatusCode::OK,
            json!({ "content": [{ "type": "text", "text": "Massa ll" }], "stop_reason": "max_tokens" }),
        ),
        (
            StatusCode::TOO_MANY_REQUESTS,
            json!({ "type": "error", "error": { "type": "rate_limit_error", "message": "slow down" } }),
        ),
    ]);
    let model = GatewayModel::new(&gateway_coding_with(&provider).await, Arc::new(|| None));
    let mut messages = vec![Message::user("Quins fitxers hi ha?")];
    let ask = async |messages: &[Message]| {
        let request = Request {
            system: "You change a tool.",
            tools: &[],
            messages,
        };
        model.respond(request).await
    };

    let first = ask(&messages).await.unwrap();

    assert_eq!(
        first,
        [
            Block::Opaque(thinking.clone()),
            Block::ToolUse {
                id: "call-1".to_string(),
                name: "list_files".to_string(),
                input: json!({}),
            },
        ]
    );

    // What the model thought goes back as it came, with what the tool said.
    messages.push(Message {
        role: tool_editor::Role::Assistant,
        content: first,
    });
    messages.push(Message {
        role: tool_editor::Role::User,
        content: vec![Block::ToolResult {
            tool_use_id: "call-1".to_string(),
            content: "- index.html (13 bytes)".to_string(),
            is_error: false,
        }],
    });
    assert_eq!(ask(&messages).await, Err(ModelError::CutShort));
    let sent = &provider.calls()[1].body["messages"];
    assert_eq!(sent[1]["content"][0], thinking);
    assert_eq!(
        sent[2]["content"][0],
        json!({
            "type": "tool_result",
            "tool_use_id": "call-1",
            "content": "- index.html (13 bytes)",
            "is_error": false,
        })
    );

    // A refusal comes through in the provider's own words.
    assert_eq!(
        ask(&messages).await,
        Err(ModelError::Refused {
            status: 429,
            message: "slow down".to_string(),
        })
    );
}

#[tokio::test]
async fn a_gateway_without_keys_says_what_is_not_set_up() {
    let gateway = serve(router(Config::new(None, None))).await;

    let live = format!("{}/voice/live", gateway.replacen("http", "ws", 1));
    let refused = tokio_tungstenite::connect_async(live).await.unwrap_err();
    let tokio_tungstenite::tungstenite::Error::Http(answer) = refused else {
        panic!("{refused}");
    };
    assert_eq!(answer.status(), StatusCode::SERVICE_UNAVAILABLE);

    let (status, answer) = post_json(&format!("{gateway}/coding/messages"), &json!({})).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(
        answer["error"],
        "the coding model is not set up on this gateway"
    );
}

#[tokio::test]
async fn one_client_can_only_call_so_often() {
    let provider = Provider::answering(vec![said(json!([]), 0, 0), said(json!([]), 0, 0)]);
    let mut config = free_coding_config(&provider).await;
    config.coding_calls = RateLimit {
        burst: 2,
        every: Duration::from_secs(60),
    };
    let gateway = serve(router(config)).await;
    let call = || async {
        let response = reqwest::Client::new()
            .post(format!("{gateway}/coding/messages"))
            .json(&json!({ "messages": [] }))
            .send()
            .await
            .unwrap();
        response.status().as_u16()
    };

    assert_eq!([call().await, call().await, call().await], [200, 200, 429]);
    assert_eq!(provider.calls().len(), 2);
}
