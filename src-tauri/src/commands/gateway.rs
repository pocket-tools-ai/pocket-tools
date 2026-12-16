//! What the interface asks of the agent gateway: how to reach its models as
//! whoever is signed in, signing in, and the plan that pays for the models.

use serde_json::Value;
use tauri::{AppHandle, State};

use super::CommandError;
use crate::{
    agent_gateway::{AgentGateway, CodingSession, Credits, VoiceSession},
    changed::{Changed, Mutated, tell},
};

/// Whoever is signed in, or their plan, is another now.
fn credits_changed<T>(app: &AppHandle, value: T) -> Mutated<T> {
    let changed = vec![Changed::Credits];
    tell(app, &changed);
    Mutated { value, changed }
}

/// What it takes to call the coding model through the agent gateway, as
/// whoever is signed in now: the interface runs the tool editor's coding
/// agent.
#[tauri::command]
#[specta::specta]
pub fn coding_session(gateway: State<'_, AgentGateway>) -> Result<CodingSession, CommandError> {
    Ok(gateway.coding_session()?)
}

/// What it takes to talk to the voice model through the agent gateway.
#[tauri::command]
#[specta::specta]
pub fn voice_session(gateway: State<'_, AgentGateway>) -> Result<VoiceSession, CommandError> {
    Ok(gateway.voice_session()?)
}

/// The app's client at Google that this device signs in with. None in a
/// build that signs nobody in.
#[tauri::command]
#[specta::specta]
pub fn google_client() -> Option<crate::GoogleClient> {
    crate::google_client()
}

/// Signs someone in at the agent gateway with the token the phone's sheet
/// gave for them. Resolves with their session, for the interface to keep.
#[tauri::command]
#[specta::specta]
pub async fn sign_in(
    app: AppHandle,
    gateway: State<'_, AgentGateway>,
    provider: String,
    token: String,
) -> Result<Mutated<String>, CommandError> {
    let session = gateway.sign_in(&provider, &token).await?;
    Ok(credits_changed(&app, session))
}

/// The session the interface kept from an earlier sign-in, or nothing: it
/// goes with every call to the tool editor's models.
#[tauri::command]
#[specta::specta]
pub fn set_session(
    app: AppHandle,
    gateway: State<'_, AgentGateway>,
    session: Option<String>,
) -> Mutated<()> {
    gateway.set_session(session);
    credits_changed(&app, ())
}

/// Hands the agent gateway the plan this phone's store sold, for whoever
/// is signed in: `{ platform, token, product }`.
#[tauri::command]
#[specta::specta]
pub async fn hand_over_plan(
    app: AppHandle,
    gateway: State<'_, AgentGateway>,
    plan: Value,
) -> Result<Mutated<()>, CommandError> {
    gateway.hand_over_plan(plan).await?;
    Ok(credits_changed(&app, ()))
}

/// What the plan of whoever is signed in has left, and when it renews.
#[tauri::command]
#[specta::specta]
pub async fn credits(gateway: State<'_, AgentGateway>) -> Result<Credits, CommandError> {
    Ok(gateway.credits().await?)
}
