//! What the interface asks of the agent gateway besides the tool editor's
//! requests: signing in, and the plan that pays for the models.

use serde_json::Value;
use tauri::State;

use super::CommandError;
use crate::agent_gateway::AgentGateway;

/// What it takes to talk to the voice model through the agent gateway:
/// `{ provider, url, session }`.
#[tauri::command]
pub fn voice_session(gateway: State<'_, AgentGateway>) -> Result<Value, CommandError> {
    Ok(gateway.voice_session()?)
}

/// The app's client id at Google, which the phone's sign-in sheet is shown
/// for. None in a build that signs nobody in.
#[tauri::command]
pub fn google_client_id() -> Option<String> {
    crate::google_client_id()
}

/// Signs someone in at the agent gateway with the token the phone's sheet
/// gave for them. Resolves with their session, for the interface to keep.
#[tauri::command]
pub async fn sign_in(
    gateway: State<'_, AgentGateway>,
    provider: String,
    token: String,
) -> Result<String, CommandError> {
    Ok(gateway.sign_in(&provider, &token).await?)
}

/// The session the interface kept from an earlier sign-in, or nothing: it
/// goes with every call to the tool editor's models.
#[tauri::command]
pub fn set_session(gateway: State<'_, AgentGateway>, session: Option<String>) {
    gateway.set_session(session);
}

/// Hands the agent gateway the plan this phone's store sold, for whoever
/// is signed in: `{ platform, token, product }`.
#[tauri::command]
pub async fn hand_over_plan(
    gateway: State<'_, AgentGateway>,
    plan: Value,
) -> Result<(), CommandError> {
    Ok(gateway.hand_over_plan(plan).await?)
}
