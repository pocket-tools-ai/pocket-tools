use std::{collections::BTreeMap, path::Path};

use tool::{
    Tool,
    api::{ApiCall, Base64},
    testing::TestTool,
};

use super::*;
use crate::{
    AllowedForNow, CallTargets, CallingTool, DecisionNeeded,
    runtime::BridgedCallError,
    testing::{Device, MemRelay},
};

const JPEG: &[u8] = b"a square picture of Marta";

fn add_files_in(dir: &Path, root: &Path, files: &mut BTreeMap<String, Vec<u8>>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            add_files_in(&path, root, files);
        } else {
            let name = path.strip_prefix(root).unwrap().to_str().unwrap();
            files.insert(name.to_string(), std::fs::read(&path).unwrap());
        }
    }
}

fn shipped_identity_files() -> BTreeMap<String, Vec<u8>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../identity");
    let mut files = BTreeMap::new();
    add_files_in(&root, &root, &mut files);
    files
}

fn shipped_identity_bundle() -> ToolBundle {
    ToolBundle::new(shipped_identity_files()).unwrap()
}

async fn device_with_identity() -> (Device, NetworkId) {
    let device = Device::new(&MemRelay::default()).await;
    device
        .tools
        .create_identity_tool_once(shipped_identity_bundle())
        .await
        .unwrap();
    let tool_id = device.tools.identity_tool_id().unwrap();
    (device, tool_id)
}

async fn call_tool_api(device: &Device, tool_id: NetworkId, method: &str, args: Value) -> Value {
    let args = args.as_array().unwrap();
    let ApiCall::ToNode(call) = ApiCall::parse(method, args).unwrap() else {
        panic!("{method} is for other tools");
    };
    let tool = device.tools.get(tool_id).await.unwrap();
    let answer = async |node: &tool_node::ToolNode| node.answer(call).await;
    device.tools.with_node(tool, answer).await.unwrap().unwrap()
}

fn marta() -> Identity {
    Identity {
        name: "Marta".to_string(),
        avatar_jpeg_base64: serde_json::from_value(json!(Base64(JPEG.to_vec()))).unwrap(),
    }
}

fn tool_that_calls_identity() -> TestTool {
    let files = shipped_identity_files();
    let definition = serde_json::from_slice(&files["functions/identity/definition.json"]).unwrap();
    TestTool::new()
        .name("Xat")
        .external_function("identity", &definition)
}

#[tokio::test(flavor = "multi_thread")]
async fn it_is_made_once_and_can_not_be_uninstalled() {
    let (device, tool_id) = device_with_identity().await;
    device
        .tools
        .create_identity_tool_once(shipped_identity_bundle())
        .await
        .unwrap();

    let installed = device.tools.installed_tools().await;
    assert_eq!(installed.len(), 1);
    assert!(installed[0].is_identity_tool);
    assert_eq!(installed[0].id, tool_id);
    device.tools.uninstall(tool_id).await.unwrap_err();
    let nobody_yet = Identity {
        name: String::new(),
        avatar_jpeg_base64: None,
    };
    assert_eq!(device.tools.identity().await.unwrap(), Some(nobody_yet));
    device.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn it_is_hers_and_stays_as_she_leaves_it() {
    let (device, tool_id) = device_with_identity().await;
    device.tools.save_identity(marta()).await.unwrap();
    let about = device.tools.tool_info(tool_id).await.unwrap();
    assert!(about.is_author);

    let mut files = shipped_identity_files();
    files.insert("AGENTS.md".to_string(), b"What Marta wrote".to_vec());
    device
        .tools
        .publish_new_version(tool_id, ToolBundle::new(files).unwrap())
        .await
        .unwrap();
    let hers = device.tools.installed_tools().await[0].bundle;
    device
        .tools
        .create_identity_tool_once(shipped_identity_bundle())
        .await
        .unwrap();

    let installed = device.tools.installed_tools().await;
    assert_eq!(installed.len(), 1);
    assert_eq!(installed[0].bundle, hers);
    assert_eq!(device.tools.identity().await.unwrap(), Some(marta()));
    device.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn what_she_saves_is_in_a_private_topic_only() {
    let (device, tool_id) = device_with_identity().await;
    device.tools.save_identity(marta()).await.unwrap();
    let renamed = Identity {
        name: "Marta Puig".to_string(),
        avatar_jpeg_base64: None,
    };
    device.tools.save_identity(renamed.clone()).await.unwrap();

    assert_eq!(device.tools.identity().await.unwrap(), Some(renamed));
    let topics = call_tool_api(&device, tool_id, "listTopics", json!([])).await;
    let topics: Vec<_> = topics.as_array().unwrap().iter().collect();
    assert_eq!(topics.len(), 1, "{topics:?}");
    assert_eq!(topics[0]["kind"], "space");
    device.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tool_she_lets_know_gets_her_name_and_her_picture() {
    let (device, identity) = device_with_identity().await;
    device.tools.save_identity(marta()).await.unwrap();
    let chat = device.create(tool_that_calls_identity()).await;
    device.tools.open(chat).await.unwrap();
    let tool: Arc<Tool> = device.tools.get(chat).await.unwrap();
    let ask = async |allowed: Vec<AllowedForNow>| {
        let page = CallingTool::from_page(&device.tools, tool.clone(), vec![], allowed, None);
        let (name, input) = ("identity".to_string(), json!({}));
        page.call(CallToOtherTools::CallOne { name, input }).await
    };

    let Err(BridgedCallError::DecisionNeeded(needed)) = ask(vec![]).await else {
        panic!("nobody asked her");
    };
    let DecisionNeeded::Permissions { permissions, .. } = *needed else {
        panic!("she was asked something else");
    };
    let allowed = AllowedForNow {
        caller: chat,
        function_hash: permissions.function_hash,
        call_targets: CallTargets::One,
        targets: vec![identity],
    };
    let told = ask(vec![allowed]).await.unwrap();

    assert_eq!(told["name"], "Marta");
    assert_eq!(told["avatar"], json!(Base64(JPEG.to_vec())));
    // Only this time: there is nothing to take back.
    assert_eq!(device.tools.identity_permissions().await.unwrap(), []);
    device.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn she_sees_who_may_know_her_and_takes_it_back() {
    let (device, identity) = device_with_identity().await;
    device.tools.save_identity(marta()).await.unwrap();
    let chat = device.create(tool_that_calls_identity()).await;
    device.tools.open(chat).await.unwrap();
    let tool = device.tools.get(chat).await.unwrap();
    let ask = async || {
        let page = CallingTool::from_page(&device.tools, tool.clone(), vec![], vec![], None);
        let (name, input) = ("identity".to_string(), json!({}));
        page.call(CallToOtherTools::CallOne { name, input }).await
    };
    let Err(BridgedCallError::DecisionNeeded(needed)) = ask().await else {
        panic!("nobody asked her");
    };
    let DecisionNeeded::Permissions { permissions, .. } = *needed else {
        panic!("she was asked something else");
    };
    let always = device.tools.set_bridged_call_permissions(
        chat,
        permissions.function_hash,
        vec![identity],
        vec![],
    );
    always.await.unwrap();
    let said = |permission| IdentityPermission {
        tool_id: chat,
        permission,
    };
    let granted = said(Permission::Granted);
    let permissions = device.tools.identity_permissions().await.unwrap();
    assert_eq!(permissions, std::slice::from_ref(&granted));
    assert_eq!(ask().await.unwrap()["name"], "Marta");

    let denied = said(Permission::Denied);
    device
        .tools
        .set_identity_permission(denied.clone())
        .await
        .unwrap();
    let permissions = device.tools.identity_permissions().await.unwrap();
    assert_eq!(permissions, [denied]);
    let Err(BridgedCallError::Failed(_)) = ask().await else {
        panic!("it still knows her, or asks her again");
    };

    device.tools.set_identity_permission(granted).await.unwrap();
    assert_eq!(ask().await.unwrap()["name"], "Marta");
    device.close().await;
}
