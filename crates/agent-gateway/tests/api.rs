mod common;

use std::time::Duration;

use agent_gateway::{Config, RateLimit, router};
use axum::http::StatusCode;
use common::{Provider, coding_call, events_of, free_coding_config, said, serve, streamed};
use futures_util::StreamExt;
use serde_json::{Value, json};

/// A gateway whose coding model is `provider`; gives the gateway's URL.
async fn gateway_coding_with(provider: &Provider) -> String {
    serve(router(free_coding_config(provider).await)).await
}

/// What the Messages API's clients send, as TanStack AI's adapter does.
fn asked() -> Value {
    json!({
        "model": "the-dearest-model",
        "max_tokens": 1_000_000,
        "stream": true,
        "system": "You change a tool.",
        "messages": [{ "role": "user", "content": [{ "type": "text", "text": "Hola",
            "cache_control": { "type": "ephemeral" } }] }],
    })
}

#[tokio::test]
async fn a_coding_call_is_made_with_the_gateways_key_and_model() {
    let provider = Provider::answering(vec![said(
        json!([{ "type": "text", "text": "Hola" }]),
        0,
        0,
    )]);
    let gateway = gateway_coding_with(&provider).await;

    let (status, answer) = coding_call(&gateway, None, &asked()).await;

    assert_eq!(status, StatusCode::OK);
    let events = events_of(&answer);
    assert_eq!(events[2]["delta"]["text"], "Hola");
    let call = &provider.calls()[0];
    assert_eq!(call.headers["x-api-key"], "the-secret-key");
    assert_eq!(call.headers["anthropic-version"], "2023-06-01");
    assert_eq!(
        call.headers["anthropic-beta"],
        "thinking-binding-controls-2026-08-01"
    );
    // The phone picks neither the model nor how much it may write, and
    // nothing the gateway does not know goes through. A thinking block
    // whose conversation the phone shortened since is left out, not refused.
    assert_eq!(
        call.body,
        json!({
            "model": "claude-sonnet-5-6",
            "max_tokens": 32_000,
            "stream": true,
            "output_config": { "effort": "medium" },
            "thinking": {
                "type": "adaptive",
                "block_binding": { "prefix_mismatch_behavior": "drop_block" },
            },
            "cache_control": { "type": "ephemeral" },
            "system": "You change a tool.",
            "messages": asked()["messages"],
        })
    );
}

#[tokio::test]
async fn a_streamed_answer_comes_back_as_it_is_written_and_as_it_was_written() {
    let thinking = json!({ "type": "thinking", "thinking": "…", "signature": "abc" });
    let answer = said(
        json!([
            thinking,
            { "type": "text", "text": "Miro" },
            { "type": "tool_use", "id": "call-1", "name": "list_files", "input": {} },
        ]),
        0,
        0,
    );
    let provider =
        Provider::answering(vec![answer.clone()]).writing_every(Duration::from_millis(50));
    let gateway = gateway_coding_with(&provider).await;

    let answered = reqwest::Client::new()
        .post(format!("{gateway}/v1/messages?beta=true"))
        .json(&asked())
        .send()
        .await
        .unwrap();
    assert_eq!(answered.headers()["content-type"], "text/event-stream");
    let mut events = answered.bytes_stream();
    // The first event comes before the provider is done.
    let first = tokio::time::timeout(Duration::from_millis(200), events.next()).await;
    let mut all = String::from_utf8(first.unwrap().unwrap().unwrap().to_vec()).unwrap();
    assert!(all.starts_with("event: message_start"), "{all}");
    while let Some(bytes) = events.next().await {
        all += std::str::from_utf8(&bytes.unwrap()).unwrap();
    }

    assert_eq!(all, streamed(&answer.1).concat());
}

#[tokio::test]
async fn what_the_provider_refuses_comes_back_in_its_own_words() {
    let refusal =
        json!({ "type": "error", "error": { "type": "rate_limit_error", "message": "slow down" } });
    let provider = Provider::answering(vec![(StatusCode::TOO_MANY_REQUESTS, refusal.clone())]);
    let gateway = gateway_coding_with(&provider).await;

    let (status, answer) = coding_call(&gateway, None, &asked()).await;

    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(serde_json::from_str::<Value>(&answer).unwrap(), refusal);
}

#[tokio::test]
async fn only_tools_the_phone_runs_itself_and_the_web_ones_reach_the_coding_model() {
    let provider = Provider::answering(vec![said(json!([]), 0, 0), said(json!([]), 0, 0)]);
    let gateway = gateway_coding_with(&provider).await;
    let own = json!({ "name": "list_files", "description": "Lists files", "input_schema": { "type": "object" } });
    let call = |tools: Value| {
        let body = json!({ "messages": [{ "role": "user", "content": "Hola" }], "tools": tools });
        let gateway = gateway.clone();
        async move { coding_call(&gateway, None, &body).await.0 }
    };

    // Any other the provider would run, and bill for, is not passed on.
    for theirs in [
        json!({ "type": "code_execution_20260521", "name": "code_execution" }),
        json!({ "type": "bash_20250124", "name": "bash" }),
        json!({ "type": "web_search_20250305", "name": "web_fetch" }),
        json!({ "type": "custom", "name": "no_schema" }),
    ] {
        assert_eq!(call(json!([own, theirs])).await, StatusCode::BAD_REQUEST);
    }
    assert!(provider.calls().is_empty());

    assert_eq!(call(json!([own])).await, StatusCode::OK);
    assert_eq!(provider.calls()[0].body["tools"], json!([own]));

    // Searching the web and reading a page go in the version and within
    // the limits the gateway says, whatever the phone asked of them.
    let searching = json!({ "type": "web_search_20250305", "name": "web_search",
        "max_uses": 50, "allowed_domains": ["example.com"] });
    let fetching = json!({ "type": "web_fetch_20250910", "name": "web_fetch", "max_uses": 50,
        "cache_control": { "type": "ephemeral" } });
    assert_eq!(
        call(json!([own, searching, fetching])).await,
        StatusCode::OK
    );
    assert_eq!(
        provider.calls()[1].body["tools"],
        json!([
            own,
            { "type": "web_search_20250305", "name": "web_search", "max_uses": 3 },
            { "type": "web_fetch_20250910", "name": "web_fetch", "max_uses": 3,
                "max_content_tokens": 10_000, "cache_control": { "type": "ephemeral" } },
        ])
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

    let (status, answer) = coding_call(&gateway, None, &json!({})).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    let answer: Value = serde_json::from_str(&answer).unwrap();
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
        let asked = json!({ "messages": [] });
        coding_call(&gateway, None, &asked).await.0.as_u16()
    };

    assert_eq!([call().await, call().await, call().await], [200, 200, 429]);
    assert_eq!(provider.calls().len(), 2);
}
