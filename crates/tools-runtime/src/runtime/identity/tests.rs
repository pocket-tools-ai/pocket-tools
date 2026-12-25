use std::{collections::BTreeMap, path::Path};

use tool::{
    Tool,
    api::{ApiCall, Base64, NodeCall},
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
        .install_or_update_identity_tool(shipped_identity_bundle())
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

async fn save_martas_identity(device: &Device, tool_id: NetworkId) {
    let tool = device.tools.get(tool_id).await.unwrap();
    // One node for all of it: what is stored lasts until it closes.
    let save = async |node: &tool_node::ToolNode| {
        let answer = async |method: &str, args: Value| {
            let call = ApiCall::parse(method, args.as_array().unwrap()).unwrap();
            let ApiCall::ToNode(call @ NodeCall::Host(_)) = call else {
                panic!("{method} is not the node's");
            };
            node.answer(call).await.unwrap()
        };
        let space = answer("createSpace", json!(["identity"])).await;
        let topic = serde_json::from_value(space.clone()).unwrap();
        let avatar = node.store_blob(JPEG.to_vec(), "image/jpeg", Some(topic));
        let avatar = avatar.await.unwrap();
        let named = json!([space, "set-identity", { "name": "Marta" }, { "blobs": [avatar] }]);
        answer("createOperation", named).await;
    };
    device.tools.with_node(tool, save).await.unwrap();
}

fn tool_that_calls_identity() -> TestTool {
    let files = shipped_identity_files();
    let definition = serde_json::from_slice(&files["functions/identity/definition.json"]).unwrap();
    TestTool::new()
        .name("Xat")
        .external_function("identity", &definition)
}

#[tokio::test(flavor = "multi_thread")]
async fn it_is_installed_once_and_can_not_be_uninstalled() {
    let (device, tool_id) = device_with_identity().await;
    device
        .tools
        .install_or_update_identity_tool(shipped_identity_bundle())
        .await
        .unwrap();

    let installed = device.tools.installed_tools().await;
    assert_eq!(installed.len(), 1);
    assert!(installed[0].is_identity_tool);
    assert_eq!(installed[0].id, tool_id);
    device.tools.uninstall(tool_id).await.unwrap_err();
    let nobody_yet = Identity {
        tool_id,
        name: String::new(),
        avatar_jpeg_base64: None,
    };
    assert_eq!(device.tools.identity().await.unwrap(), Some(nobody_yet));
    device.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_newer_one_the_app_carries_takes_its_place_with_its_data() {
    let (device, tool_id) = device_with_identity().await;
    save_martas_identity(&device, tool_id).await;
    let mut files = shipped_identity_files();
    files.insert("ui/new.txt".to_string(), b"new".to_vec());

    let newer = ToolBundle::new(files).unwrap();
    device
        .tools
        .install_or_update_identity_tool(newer.clone())
        .await
        .unwrap();

    assert_eq!(device.tools.installed_tools().await.len(), 1);
    let file = device.tools.tool_file(tool_id, "new.txt").await;
    assert_eq!(file, Some(b"new".to_vec()));
    let marta = Identity {
        tool_id,
        name: "Marta".to_string(),
        avatar_jpeg_base64: serde_json::from_value(json!(Base64(JPEG.to_vec()))).unwrap(),
    };
    assert_eq!(device.tools.identity().await.unwrap(), Some(marta));
    let runs = device.tools.installed_tools().await[0].bundle;
    device
        .tools
        .install_or_update_identity_tool(newer)
        .await
        .unwrap();
    assert_eq!(device.tools.installed_tools().await[0].bundle, runs);
    device.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn what_she_saves_is_in_a_private_topic_only() {
    let (device, tool_id) = device_with_identity().await;
    save_martas_identity(&device, tool_id).await;

    let topics = call_tool_api(&device, tool_id, "listTopics", json!([])).await;
    let topics: Vec<_> = topics.as_array().unwrap().iter().collect();
    assert_eq!(topics.len(), 1, "{topics:?}");
    assert_eq!(topics[0]["kind"], "space");
    device.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tool_she_lets_know_gets_her_name_and_her_picture() {
    let (device, identity) = device_with_identity().await;
    save_martas_identity(&device, identity).await;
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
    device.close().await;
}
