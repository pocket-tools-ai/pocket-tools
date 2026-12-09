use serde::Serialize;
use tauri::{AppHandle, State};
use tool::ToolBundle;

use super::CommandError;

use crate::{
    links::{self, MAX_ZIP_BYTES},
    opened_files::{self, OpenedFiles},
    pending_installs::{self, PendingInstalls},
    tools::{ChangeRequestView, EditOutcome, PendingInstall, ToolStatus, Tools},
};

/// What an edited tool may unpack to.
const MAX_UNPACKED_BYTES: u64 = 64 * 1024 * 1024;

#[tauri::command]
pub async fn delete_tool(tools: State<'_, Tools>, tool_id: String) -> Result<(), CommandError> {
    tools.uninstall(&tool_id).await?;
    Ok(())
}

/// A shared tool, checked: waiting for the person to agree to install it, or
/// installed before.
#[derive(Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Checked {
    Pending {
        pending_id: String,
        name: String,
        icon: Vec<u8>,
        icon_type: &'static str,
    },
    AlreadyInstalled {
        tool_id: String,
    },
}

/// Gets the tool a link or a tool file points to, and compiles it: its rules
/// must compile and its scenarios hold. A link's tool comes from its topic:
/// its newest version, checked. Files are those the system opened with the
/// app or that were dropped on it.
#[tauri::command]
pub async fn check_tool(
    app: AppHandle,
    tools: State<'_, Tools>,
    pending: State<'_, PendingInstalls>,
    url: String,
) -> Result<Checked, CommandError> {
    let pending_install = match opened_files::tool_file_at(&url) {
        Some(file) => {
            let zip = opened_files::read(&app, file)?;
            PendingInstall::from_file(pending_installs::compile(zip).await?)
        }
        None => match tools.check_link(&links::key_in(&url)?).await? {
            Ok(pending) => pending,
            Err(tool_id) => return Ok(Checked::AlreadyInstalled { tool_id }),
        },
    };
    let tool = &pending_install.tool;
    let name = pending_install
        .description
        .as_ref()
        .map(|description| description.name.clone())
        .unwrap_or_else(|| tool.manifest.name.clone());
    let icon = tool.files()[&tool.manifest.icon].clone();
    let icon_type = image_type(&tool.manifest.icon);
    Ok(Checked::Pending {
        pending_id: pending.keep(pending_install),
        name,
        icon,
        icon_type,
    })
}

fn image_type(path: &str) -> &'static str {
    match path.rsplit_once('.').map(|(_, extension)| extension) {
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        _ => "image/svg+xml",
    }
}

#[tauri::command]
pub async fn install(
    tools: State<'_, Tools>,
    pending: State<'_, PendingInstalls>,
    pending_id: String,
) -> Result<String, CommandError> {
    let tool = pending
        .take(&pending_id)
        .ok_or("that install is no longer pending")?;
    Ok(tools.install(tool).await?)
}

#[tauri::command]
pub fn cancel_install(pending: State<'_, PendingInstalls>, pending_id: String) {
    pending.take(&pending_id);
}

/// The link that installs the tool: it names the tool's topic, so it keeps
/// installing the newest version.
#[tauri::command]
pub async fn share_tool(tools: State<'_, Tools>, tool_id: String) -> Result<String, CommandError> {
    Ok(tools.share_link(&tool_id).await?)
}

/// Edits the tool with an edited zip of it: the owner publishes it as the
/// newest version; anyone else suggests it to the owner.
#[tauri::command]
pub async fn edit_tool(
    tools: State<'_, Tools>,
    tool_id: String,
    zip: Vec<u8>,
    summary: String,
) -> Result<EditOutcome, CommandError> {
    if zip.len() as u64 > MAX_ZIP_BYTES {
        return Err(format!("the tool is larger than {MAX_ZIP_BYTES} bytes").into());
    }
    let bundle = ToolBundle::from_zip(&zip, MAX_UNPACKED_BYTES)?;
    Ok(tools.edit(&tool_id, bundle, &summary).await?)
}

#[tauri::command]
pub async fn tool_status(
    tools: State<'_, Tools>,
    tool_id: String,
) -> Result<ToolStatus, CommandError> {
    Ok(tools.status(&tool_id).await?)
}

#[tauri::command]
pub async fn change_requests(
    tools: State<'_, Tools>,
    tool_id: String,
) -> Result<Vec<ChangeRequestView>, CommandError> {
    Ok(tools.change_requests(&tool_id).await?)
}

#[tauri::command]
pub async fn accept_change_request(
    tools: State<'_, Tools>,
    tool_id: String,
    change_request: String,
) -> Result<String, CommandError> {
    Ok(tools.accept(&tool_id, &change_request).await?)
}

/// Clones the tool as a new tool of this device's, called `name`; gives the
/// clone's id.
#[tauri::command]
pub async fn clone_tool(
    tools: State<'_, Tools>,
    tool_id: String,
    name: String,
) -> Result<String, CommandError> {
    Ok(tools.clone_tool(&tool_id, &name).await?)
}

/// The tool files the system opened with the app since the last call.
#[tauri::command]
pub fn take_opened_files(opened: State<'_, OpenedFiles>) -> Vec<String> {
    opened.take().into_iter().map(String::from).collect()
}
