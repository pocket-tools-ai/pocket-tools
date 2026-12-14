//! What a tool on show asks for through the tool API, answered from the
//! tool's network or, for a tool editor's draft, from the editor's stand-in
//! backend. Which calls there are is `tool::api`'s to say.

use futures::{Stream, StreamExt};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Emitter, State};

use super::CommandError;
use tauri_plugin_subscriptions::subscription;
use tokio_stream::wrappers::WatchStream;
use tool::api::{self, Log, Member};
use tool_node::{EphemeralMessage, TopicId};

use crate::{
    editors::{Editors, StandIn},
    tools::Tools,
};

/// Whose calls these are: those of an open tool, of the draft on show in a
/// tool editor, or of the page a tool editor's check renders.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Target {
    Tool(String),
    Editor(String),
    Render(String),
}

/// Starts the tool's network; it runs until the tool is closed.
#[tauri::command]
pub async fn open_tool(tools: State<'_, Tools>, tool_id: String) -> Result<(), CommandError> {
    tools.open(&tool_id).await?;
    Ok(())
}

#[tauri::command]
pub async fn close_tool(tools: State<'_, Tools>, tool_id: String) -> Result<(), CommandError> {
    tools.close(&tool_id).await;
    Ok(())
}

/// A call through the tool API: a method's name and its arguments, as the
/// tool made it.
#[tauri::command]
pub async fn tool_call(
    tools: State<'_, Tools>,
    editors: State<'_, Editors>,
    target: Target,
    method: String,
    args: Vec<Value>,
) -> Result<Value, CommandError> {
    match target {
        Target::Tool(tool_id) => {
            let node = tools.node(&tool_id).await?;
            Ok(api::call(&mut &*node, &method, &args).await?)
        }
        Target::Editor(editor_id) => Ok(editors
            .call(&editor_id, StandIn::Shown, &method, &args)
            .await?),
        Target::Render(editor_id) => Ok(editors
            .call(&editor_id, StandIn::Rendered, &method, &args)
            .await?),
    }
}

/// What the UI hears for each short-lived message an open tool receives.
/// A draft in the tool editor receives none: nobody else is there.
pub const EPHEMERAL_EVENT: &str = "ephemeral-message";

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct EphemeralEvent<'a> {
    tool_id: &'a str,
    message: &'a EphemeralMessage,
}

pub fn emit_ephemeral(app: &AppHandle, tool_id: &str, message: &EphemeralMessage) {
    let _ = app.emit(EPHEMERAL_EVENT, EphemeralEvent { tool_id, message });
}

/// Every author's log in the topic: all first, then what each added.
#[subscription]
pub async fn subscribe_to_logs(
    tools: State<'_, Tools>,
    editors: State<'_, Editors>,
    target: Target,
    topic: String,
) -> Result<impl Stream<Item = Result<Vec<Log>, String>> + use<>, CommandError> {
    let logs = match target {
        Target::Tool(tool_id) => {
            let topic: TopicId = topic.parse()?;
            let logs = tools.node(&tool_id).await?.store().watch_logs(&topic);
            logs.map(|logs| logs.map_err(|error| error.to_string()))
                .boxed()
        }
        Target::Editor(editor_id) => editors
            .watch_logs(&editor_id, StandIn::Shown, topic)
            .await?
            .map(Ok)
            .boxed(),
        Target::Render(editor_id) => editors
            .watch_logs(&editor_id, StandIn::Rendered, topic)
            .await?
            .map(Ok)
            .boxed(),
    };
    Ok(logs)
}

/// Who is in the private topic, now and after each change.
#[subscription]
pub async fn subscribe_to_members(
    tools: State<'_, Tools>,
    editors: State<'_, Editors>,
    target: Target,
    topic: String,
) -> Result<impl Stream<Item = Result<Vec<Member>, String>> + use<>, CommandError> {
    let members = match target {
        Target::Tool(tool_id) => {
            let topic: TopicId = topic.parse()?;
            let members = tools.node(&tool_id).await?.members(&topic).await?;
            WatchStream::new(members).map(Ok).boxed()
        }
        Target::Editor(editor_id) => editors
            .watch_members(&editor_id, StandIn::Shown, topic)
            .await?
            .map(Ok)
            .boxed(),
        Target::Render(editor_id) => editors
            .watch_members(&editor_id, StandIn::Rendered, topic)
            .await?
            .map(Ok)
            .boxed(),
    };
    Ok(members)
}
