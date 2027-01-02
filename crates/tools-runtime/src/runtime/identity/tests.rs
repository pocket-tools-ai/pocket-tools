use std::{collections::BTreeMap, path::Path};

use serde_json::Value;
use tool::{
    api::{ApiCall, OwnCodeCall},
    testing::TestTool,
};

use super::*;
use crate::{
    AllowedForNow, CallTargets, DecisionNeeded, PersonsDecisions,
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

async fn device_with_identity() -> (Device, ToolId) {
    let device = Device::new(&MemRelay::default()).await;
    device
        .tools
        .create_identity_tool_once(shipped_identity_bundle())
        .await
        .unwrap();
    let tool_id = device.tools.identity_tool_id().unwrap();
    (device, tool_id)
}

async fn call_tool_api(device: &Device, tool_id: ToolId, method: &str, args: Value) -> Value {
    let args = args.as_array().unwrap();
    let ApiCall::ToNode(call) = ApiCall::parse(method, args).unwrap() else {
        panic!("{method} is for other tools");
    };
    let tool = device.tools.compiled_tool(tool_id).await.unwrap();
    let answer = async |node: &tool_node::ToolNode| node.answer(call).await;
    device.tools.with_node(tool, answer).await.unwrap().unwrap()
}

async fn save_marta(device: &Device) {
    let jpeg_base64 = Base64(JPEG.to_vec()).to_string();
    let avatar = AvatarChange::Replaced { jpeg_base64 };
    device.tools.save_identity("Marta", avatar).await.unwrap();
}

async fn assert_saved(device: &Device, name: &str, avatar_jpeg: Option<&[u8]>) {
    let tools = &device.tools;
    assert_eq!(tools.identity_name().await.unwrap().as_deref(), Some(name));
    let saved = tools.identity_avatar_jpeg().await.unwrap();
    assert_eq!(saved.map(|Base64(jpeg)| jpeg).as_deref(), avatar_jpeg);
}

async fn who_am_i(
    device: &Device,
    chat: ToolId,
    decisions: &PersonsDecisions,
) -> Result<Value, BridgedCallError> {
    let asks = OwnCodeCall::Query {
        name: "who-am-i".to_string(),
        input: json!({}),
        followed_as: None,
    };
    let mut answered = device.tools.run_own_code(chat, asks, decisions).await?;
    Ok(answered["output"].take())
}

fn tool_that_calls_identity() -> TestTool {
    let files = shipped_identity_files();
    let definition = serde_json::from_slice(&files["queries/identity/definition.json"]).unwrap();
    TestTool::new()
        .name("Xat")
        .query(
            "who-am-i",
            "export function query(input, ctx) { return ctx.queryTool('identity', {}); }",
        )
        .external_query("queries/who-am-i", "identity", &definition)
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
    assert_saved(&device, "", None).await;
    device.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn it_is_hers_and_stays_as_she_leaves_it() {
    let (device, tool_id) = device_with_identity().await;
    save_marta(&device).await;
    let about = device.tools.tool_info(tool_id).await.unwrap();
    assert!(about.is_author);

    let mut files = shipped_identity_files();
    files.insert("AGENTS.md".to_string(), b"What Marta wrote".to_vec());
    device
        .tools
        .publish_new_version(tool_id, ToolBundle::new(files).unwrap())
        .await
        .unwrap();
    let hers = device.tools.installed_tools().await[0].running_bundle;
    device
        .tools
        .create_identity_tool_once(shipped_identity_bundle())
        .await
        .unwrap();

    let installed = device.tools.installed_tools().await;
    assert_eq!(installed.len(), 1);
    assert_eq!(installed[0].running_bundle, hers);
    assert_saved(&device, "Marta", Some(JPEG)).await;
    device.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn what_she_saves_is_in_a_private_group_only() {
    let (device, tool_id) = device_with_identity().await;
    save_marta(&device).await;
    let renamed = device
        .tools
        .save_identity("Marta Puig", AvatarChange::LeftAsItWas);
    renamed.await.unwrap();
    assert_saved(&device, "Marta Puig", Some(JPEG)).await;
    let without_picture = device
        .tools
        .save_identity("Marta Puig", AvatarChange::Removed);
    without_picture.await.unwrap();
    assert_saved(&device, "Marta Puig", None).await;

    let topics = call_tool_api(&device, tool_id, "listTopics", json!([])).await;
    let topics: Vec<_> = topics.as_array().unwrap().iter().collect();
    assert_eq!(topics.len(), 1, "{topics:?}");
    assert_eq!(topics[0]["kind"], "group");
    device.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tool_she_lets_know_gets_her_name_and_her_picture() {
    let (device, identity) = device_with_identity().await;
    save_marta(&device).await;
    let chat = device.create(tool_that_calls_identity()).await;
    device.tools.open(chat).await.unwrap();
    let ask = async |allowed_for_now: Vec<AllowedForNow>| {
        let decisions = PersonsDecisions {
            allowed_for_now,
            ..PersonsDecisions::default()
        };
        who_am_i(&device, chat, &decisions).await
    };

    let Err(BridgedCallError::DecisionNeeded(needed)) = ask(vec![]).await else {
        panic!("nobody asked her");
    };
    let DecisionNeeded::Permissions { permissions, .. } = *needed else {
        panic!("she was asked something else");
    };
    let allowed = AllowedForNow {
        caller: chat,
        definition_hash: permissions.definition_hash,
        call_targets: CallTargets::One,
        targets: vec![identity],
    };
    let told = ask(vec![allowed]).await.unwrap();

    assert_eq!(told["name"], "Marta");
    assert_eq!(told["avatar"], json!(Base64(JPEG.to_vec())));
    assert_eq!(device.tools.identity_permissions().await.unwrap(), []);
    device.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn she_sees_who_may_know_her_and_takes_it_back() {
    let (device, identity) = device_with_identity().await;
    save_marta(&device).await;
    let chat = device.create(tool_that_calls_identity()).await;
    device.tools.open(chat).await.unwrap();
    let ask = async || {
        let decisions = PersonsDecisions::default();
        who_am_i(&device, chat, &decisions).await
    };
    let Err(BridgedCallError::DecisionNeeded(needed)) = ask().await else {
        panic!("nobody asked her");
    };
    let DecisionNeeded::Permissions { permissions, .. } = *needed else {
        panic!("she was asked something else");
    };
    let always = device.tools.set_bridged_call_permissions(
        chat,
        permissions.definition_hash,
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
