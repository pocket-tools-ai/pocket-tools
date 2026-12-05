use std::{
    collections::VecDeque,
    fs,
    sync::{Arc, Mutex},
};

use claude_agent::{ClaudeAgent, ClientError, MessagesApi};
use coding_agent::{AgentError, CodingAgent, ToolFiles};
use sandbox::QuickJsSandbox;
use schema::JsonSchemaValidator;
use serde_json::{Value, json};

/// Plays the model's side of a conversation from a script and keeps what it
/// was sent.
struct ScriptedApi {
    answers: Mutex<VecDeque<Value>>,
    requests: Mutex<Vec<Value>>,
}

impl ScriptedApi {
    fn new(answers: Vec<Value>) -> Self {
        ScriptedApi {
            answers: Mutex::new(answers.into()),
            requests: Mutex::new(Vec::new()),
        }
    }

    fn requests(&self) -> Vec<Value> {
        self.requests.lock().unwrap().clone()
    }

    fn last_messages(&self) -> Vec<Value> {
        let requests = self.requests();
        requests.last().unwrap()["messages"]
            .as_array()
            .unwrap()
            .clone()
    }
}

impl MessagesApi for &ScriptedApi {
    async fn create(&self, body: &Value) -> Result<Value, ClientError> {
        self.requests.lock().unwrap().push(body.clone());
        let answer = self
            .answers
            .lock()
            .unwrap()
            .pop_front()
            .expect("the script has an answer left");
        if answer["api_down"] == true {
            return Err(ClientError::Network("down".to_string()));
        }
        Ok(answer)
    }
}

fn api_down() -> Value {
    json!({ "api_down": true })
}

fn calls(tool_calls: &[(&str, &str, Value)]) -> Value {
    let content: Vec<Value> = tool_calls
        .iter()
        .map(|(id, name, input)| json!({ "type": "tool_use", "id": id, "name": name, "input": input }))
        .collect();
    json!({ "stop_reason": "tool_use", "content": content })
}

fn says(text: &str) -> Value {
    json!({ "stop_reason": "end_turn", "content": [{ "type": "text", "text": text }] })
}

fn tool_files() -> (tempfile::TempDir, ToolFiles) {
    let dir = tempfile::tempdir().unwrap();
    let files = [
        (
            "manifest.json",
            r#"{ "name": "Compra", "icon": "icon.svg" }"#,
        ),
        ("icon.svg", "<svg/>"),
        ("style.css", "h1 { font-size: 20px; }\n"),
    ];
    for (path, contents) in files {
        fs::write(dir.path().join(path), contents).unwrap();
    }
    let tool_files = ToolFiles::new(
        dir.path().to_path_buf(),
        Arc::new(JsonSchemaValidator::default()),
        Arc::new(QuickJsSandbox::default()),
    );
    (dir, tool_files)
}

async fn edit(api: &ScriptedApi, tool_files: &ToolFiles) -> Result<String, AgentError> {
    ClaudeAgent::new(api, "How tools are built.")
        .edit("Fes el títol més gran", tool_files)
        .await
}

#[tokio::test]
async fn runs_the_models_tool_calls_and_returns_what_it_says() {
    let (_dir, tool_files) = tool_files();
    let api = ScriptedApi::new(vec![
        calls(&[("call-1", "read_file", json!({ "path": "style.css" }))]),
        calls(&[(
            "call-2",
            "edit_file",
            json!({ "path": "style.css", "old_text": "20px", "new_text": "32px" }),
        )]),
        says("Ara el títol és més gran."),
    ]);

    assert_eq!(
        edit(&api, &tool_files).await,
        Ok("Ara el títol és més gran.".to_string())
    );
    assert_eq!(
        tool_files.read("style.css").unwrap(),
        "h1 { font-size: 32px; }\n"
    );

    let second_request = &api.requests()[1]["messages"];
    assert_eq!(
        second_request[0],
        json!({ "role": "user", "content": "Fes el títol més gran" })
    );
    assert_eq!(second_request[1]["role"], "assistant");
    assert_eq!(second_request[2]["content"][0]["tool_use_id"], "call-1");
    assert_eq!(
        second_request[2]["content"][0]["content"],
        "h1 { font-size: 20px; }\n"
    );
    assert_eq!(second_request[2]["content"][0]["is_error"], false);
}

#[tokio::test]
async fn every_result_of_one_answer_goes_back_in_one_message() {
    let (_dir, tool_files) = tool_files();
    let api = ScriptedApi::new(vec![
        calls(&[
            ("call-1", "read_file", json!({ "path": "style.css" })),
            ("call-2", "read_file", json!({ "path": "nope.css" })),
        ]),
        says("Fet."),
    ]);

    edit(&api, &tool_files).await.unwrap();

    let results = api.requests()[1]["messages"][2]["content"].clone();
    assert_eq!(results.as_array().unwrap().len(), 2);
    assert_eq!(results[1]["tool_use_id"], "call-2");
    assert_eq!(results[1]["is_error"], true);
    assert_eq!(results[1]["content"], "nope.css does not exist");
}

#[tokio::test]
async fn a_tool_that_no_longer_loads_is_sent_back_to_be_fixed() {
    let (_dir, tool_files) = tool_files();
    let api = ScriptedApi::new(vec![
        calls(&[("call-1", "delete_file", json!({ "path": "icon.svg" }))]),
        says("Fet."),
        calls(&[(
            "call-2",
            "create_file",
            json!({ "path": "icon.svg", "contents": "<svg/>" }),
        )]),
        says("Ara sí."),
    ]);

    assert_eq!(edit(&api, &tool_files).await, Ok("Ara sí.".to_string()));

    let sent_back = api.requests()[2]["messages"][4]["content"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(sent_back.contains("The tool does not load"), "{sent_back}");
}

#[tokio::test]
async fn gives_up_on_a_tool_that_stays_broken() {
    let (_dir, tool_files) = tool_files();
    let mut script = vec![calls(&[(
        "call-1",
        "delete_file",
        json!({ "path": "icon.svg" }),
    )])];
    script.extend((0..4).map(|_| says("Fet.")));
    let api = ScriptedApi::new(script);

    assert!(matches!(
        edit(&api, &tool_files).await,
        Err(AgentError::StillBroken(_))
    ));
}

#[tokio::test]
async fn a_declined_or_cut_off_answer_is_an_error() {
    let (_dir, tool_files) = tool_files();
    let declined = ScriptedApi::new(vec![json!({ "stop_reason": "refusal", "content": [] })]);
    assert_eq!(edit(&declined, &tool_files).await, Err(AgentError::Refused));

    let cut_off = ScriptedApi::new(vec![json!({ "stop_reason": "max_tokens", "content": [] })]);
    assert_eq!(edit(&cut_off, &tool_files).await, Err(AgentError::CutOff));
}

#[tokio::test]
async fn the_request_asks_for_sonnet_with_the_file_tools_and_caching() {
    let (_dir, tool_files) = tool_files();
    let api = ScriptedApi::new(vec![says("Fet.")]);
    edit(&api, &tool_files).await.unwrap();

    let request = &api.requests()[0];
    assert_eq!(request["model"], "claude-sonnet-5-5");
    assert_eq!(request["system"][0]["cache_control"]["type"], "ephemeral");
    assert!(
        request["system"][0]["text"]
            .as_str()
            .unwrap()
            .ends_with("How tools are built.")
    );
    let tool_names: Vec<_> = request["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| tool["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        tool_names,
        [
            "list_files",
            "read_file",
            "edit_file",
            "create_file",
            "delete_file",
            "check"
        ]
    );
    for removed_parameter in ["temperature", "top_p", "top_k", "thinking", "tool_choice"] {
        assert!(
            request.get(removed_parameter).is_none(),
            "{removed_parameter}"
        );
    }
}

#[tokio::test]
async fn a_later_request_builds_on_the_earlier_ones() {
    let (_dir, tool_files) = tool_files();
    let api = ScriptedApi::new(vec![
        calls(&[(
            "call-1",
            "edit_file",
            json!({ "path": "style.css", "old_text": "20px", "new_text": "32px" }),
        )]),
        says("Ara el títol és més gran."),
        says("Ara una mica més petit."),
    ]);
    let agent = ClaudeAgent::new(&api, "How tools are built.");

    agent
        .edit("Fes el títol més gran", &tool_files)
        .await
        .unwrap();
    agent.edit("Una mica més petit", &tool_files).await.unwrap();

    let messages = api.last_messages();
    assert_eq!(messages.len(), 5);
    assert_eq!(messages[0]["content"], "Fes el títol més gran");
    assert_eq!(messages[2]["content"][0]["tool_use_id"], "call-1");
    assert_eq!(
        messages[3]["content"][0]["text"],
        "Ara el títol és més gran."
    );
    assert_eq!(
        messages[4],
        json!({ "role": "user", "content": "Una mica més petit" })
    );
}

#[tokio::test]
async fn a_failed_request_leaves_no_trace_in_the_conversation() {
    let (_dir, tool_files) = tool_files();
    let api = ScriptedApi::new(vec![
        says("Fet."),
        calls(&[("call-1", "read_file", json!({ "path": "style.css" }))]),
        api_down(),
        says("Ara sí."),
    ]);
    let agent = ClaudeAgent::new(&api, "How tools are built.");

    agent.edit("Primer", &tool_files).await.unwrap();
    assert!(matches!(
        agent.edit("Segon", &tool_files).await,
        Err(AgentError::Network(_))
    ));
    agent.edit("Tercer", &tool_files).await.unwrap();

    let contents: Vec<_> = api
        .last_messages()
        .iter()
        .map(|message| message["content"].clone())
        .collect();
    assert_eq!(contents.len(), 3);
    assert_eq!(contents[0], "Primer");
    assert_eq!(contents[2], "Tercer");
}

#[tokio::test]
async fn a_new_agent_starts_a_new_conversation() {
    let (_dir, tool_files) = tool_files();
    let api = ScriptedApi::new(vec![says("Fet."), says("Fet.")]);

    ClaudeAgent::new(&api, "How tools are built.")
        .edit("Primer", &tool_files)
        .await
        .unwrap();
    ClaudeAgent::new(&api, "How tools are built.")
        .edit("Segon", &tool_files)
        .await
        .unwrap();

    assert_eq!(
        api.last_messages(),
        vec![json!({ "role": "user", "content": "Segon" })]
    );
}

#[tokio::test]
async fn old_tool_results_are_cleared_by_the_api_not_by_us() {
    let (_dir, tool_files) = tool_files();
    let api = ScriptedApi::new(vec![says("Fet.")]);
    edit(&api, &tool_files).await.unwrap();

    let edits = &api.requests()[0]["context_management"]["edits"];
    assert_eq!(edits[0]["type"], "clear_tool_uses_20250919");
    assert_eq!(api.requests()[0]["cache_control"]["type"], "ephemeral");
}
