use serde_json::json;
use tool::{
    ToolId,
    api::OwnCodeCall,
    testing::{TestTool, definition},
};
use tools_runtime::{BridgedCallError, DataFolder, DecisionNeeded, PersonsDecisions, ToolsRuntime};

async fn create(runtime: &ToolsRuntime, files: TestTool) -> ToolId {
    let first_version = runtime.add_genesis_by_this_device(files.bundle()).unwrap();
    runtime.create_tool(first_version).await.unwrap()
}

async fn decide(runtime: &ToolsRuntime, needed: DecisionNeeded) {
    let DecisionNeeded::Permissions { permissions, .. } = needed else {
        panic!("this program lets no tool change anything");
    };
    let can_answer: Vec<ToolId> = permissions
        .targets
        .iter()
        .map(|target| target.tool_id)
        .collect();
    runtime
        .set_bridged_call_permissions(
            permissions.caller,
            permissions.definition_hash,
            can_answer,
            Vec::new(),
        )
        .await
        .unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_program_without_a_screen_creates_tools_and_carries_calls_between_them() {
    let folder = tempfile::tempdir().unwrap();
    let data_folder = DataFolder::new(folder.path().into()).unwrap();
    let (runtime, _) = ToolsRuntime::open_in(data_folder, None, None, None)
        .await
        .unwrap();
    let greeting = definition("greeting", json!({ "readOnlyHint": true }));
    let greeter = create(
        &runtime,
        TestTool::new().name("Saluda").query_for_other_tools(
            "greeting",
            &greeting,
            "export function query() { return { text: 'Hola' }; }",
        ),
    )
    .await;
    let caller = create(
        &runtime,
        TestTool::new()
            .name("Pregunta")
            .query(
                "ask",
                "export function query(input, ctx) { return ctx.queryTool('greeting', {}); }",
            )
            .external_query("queries/ask", "greeting", &greeting),
    )
    .await;

    runtime.open(caller).await.unwrap();
    let ask = async || {
        let call = OwnCodeCall::Query {
            name: "ask".to_string(),
            input: json!({}),
            followed_as: None,
        };
        runtime
            .run_own_code(caller, call, &PersonsDecisions::default())
            .await
    };
    let Err(BridgedCallError::DecisionNeeded(needed)) = ask().await else {
        panic!("nobody said yet which tools may answer");
    };
    decide(&runtime, *needed).await;
    assert_eq!(ask().await.unwrap()["output"], json!({ "text": "Hola" }));

    runtime.uninstall(greeter).await.unwrap();
    let installed = runtime.installed_tools().await;
    assert_eq!(installed.len(), 1);
    assert_eq!(installed[0].id, caller);
    runtime.shut_down().await;
}
