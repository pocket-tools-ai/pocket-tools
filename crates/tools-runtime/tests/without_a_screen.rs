//! A program with no screen, built on the runtime alone: it installs two
//! tools, one calls the other, and what a person would be asked it decides
//! by a rule of its own.

use serde_json::json;
use tool::{
    NetworkId,
    api::CallToOtherTools,
    testing::{TestTool, definition},
};
use tools_runtime::{
    BridgedCallError, CallingTool, DataFolder, DecisionNeeded, PermissionsDecision, ToolsRuntime,
};

async fn install(runtime: &ToolsRuntime, files: TestTool) -> NetworkId {
    let checked = runtime.check(files.bundle()).await.unwrap().unwrap();
    runtime.install(checked).await.unwrap()
}

/// The rule: whichever tools can answer may, and nothing is ever changed or
/// deleted.
async fn decide(runtime: &ToolsRuntime, needed: DecisionNeeded) {
    let DecisionNeeded::Permissions { permissions, .. } = needed else {
        panic!("this program lets no tool change anything");
    };
    let can_answer: Vec<NetworkId> = permissions
        .targets
        .iter()
        .map(|target| target.tool_id)
        .collect();
    let decision = PermissionsDecision::Grant {
        targets: can_answer.clone(),
    };
    runtime
        .set_bridged_call_permissions(
            permissions.caller,
            permissions.function_hash,
            can_answer,
            decision,
        )
        .await
        .unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_program_without_a_screen_installs_tools_and_carries_calls_between_them() {
    let folder = tempfile::tempdir().unwrap();
    let data_folder = DataFolder::new(folder.path().into()).unwrap();
    let (runtime, _) = ToolsRuntime::open_in(data_folder, None, None)
        .await
        .unwrap();
    let greeting = definition("greeting", json!({ "readOnlyHint": true }));
    let greeter = install(
        &runtime,
        TestTool::new().name("Saluda").function(
            "greeting",
            &greeting,
            "export function call() { return { text: 'Hola' }; }",
        ),
    )
    .await;
    let caller = install(
        &runtime,
        TestTool::new()
            .name("Pregunta")
            .external_function("greeting", &greeting),
    )
    .await;

    let calling_tool = CallingTool::from_page(
        &runtime,
        runtime.get(caller).await.unwrap(),
        Vec::new(),
        Vec::new(),
        None,
    );
    let call = CallToOtherTools::CallOne {
        name: "greeting".to_string(),
        input: json!({}),
    };
    let Err(BridgedCallError::DecisionNeeded(needed)) = calling_tool.call(call.clone()).await
    else {
        panic!("nobody said yet which tools may answer");
    };
    decide(&runtime, *needed).await;
    assert_eq!(
        calling_tool.call(call).await.unwrap(),
        json!({ "text": "Hola" })
    );

    runtime.uninstall(greeter).await.unwrap();
    let installed = runtime.installed_tools().await;
    assert_eq!(installed.len(), 1);
    assert_eq!(installed[0].id, caller);
    runtime.shut_down().await;
}
