//! On Linux only, where the app cancels the echo itself (`voice_sound.rs`). Only the app's own
//! window may use them, never a tool's.

use tauri::ipc::{Channel, InvokeBody, InvokeResponseBody, Request};
use tauri::{State, Webview};

use super::CommandError;
use crate::voice_sound::{SpeakerNews, VoiceSound};

fn only_the_app(webview: &Webview) -> Result<(), CommandError> {
    if webview.label() == "main" {
        Ok(())
    } else {
        Err("only the app's own window may use the microphone".into())
    }
}

/// The end-to-end builds may turn it off, to measure what the echo does without it.
fn cancels_echo() -> bool {
    !(cfg!(feature = "e2e-tests")
        && std::env::var("VOICE_ECHO_CANCELLER").is_ok_and(|value| value == "off"))
}

/// `heard` gets 40 ms at a time, as 16-bit little-endian samples at 16 kHz.
#[tauri::command]
pub fn open_microphone(
    webview: Webview,
    sound: State<'_, VoiceSound>,
    heard: Channel<InvokeResponseBody>,
) -> Result<u32, CommandError> {
    only_the_app(&webview)?;
    Ok(sound.open_microphone(cancels_echo(), move |pcm16| {
        let _ = heard.send(InvokeResponseBody::Raw(pcm16));
    })?)
}

#[tauri::command]
pub fn close_microphone(sound: State<'_, VoiceSound>, id: u32) {
    sound.close_microphone(id);
}

#[tauri::command]
pub fn open_speaker(
    webview: Webview,
    sound: State<'_, VoiceSound>,
    news: Channel<SpeakerNews>,
) -> Result<u32, CommandError> {
    only_the_app(&webview)?;
    Ok(sound.open_speaker(move |now| {
        let _ = news.send(now);
    })?)
}

/// The body is 32-bit float samples in the machine's byte order, at the rate in the
/// `voice-rate` header.
#[tauri::command]
pub fn play_voice(sound: State<'_, VoiceSound>, request: Request<'_>) -> Result<(), CommandError> {
    let InvokeBody::Raw(bytes) = request.body() else {
        return Err("the sound to play comes as bytes".into());
    };
    let rate: u32 = request
        .headers()
        .get("voice-rate")
        .and_then(|rate| rate.to_str().ok()?.parse().ok())
        .ok_or("the sound to play has no rate")?;
    let samples: Vec<f32> = bytes
        .chunks_exact(4)
        .map(|sample| f32::from_ne_bytes(sample.try_into().unwrap()))
        .collect();
    Ok(sound.play(&samples, rate)?)
}

#[tauri::command]
pub fn stop_playing_voice(sound: State<'_, VoiceSound>) {
    sound.stop_playing();
}

#[tauri::command]
pub fn close_speaker(sound: State<'_, VoiceSound>, id: u32) {
    sound.close_speaker(id);
}
