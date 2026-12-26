//! The tool editor's microphone and speaker on Linux, where the app plays and
//! hears the voice model itself so that it can cancel its echo. Only the
//! app's own window may use them, never a tool's.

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

/// Whether the echo canceller runs. The end-to-end builds may turn it off
/// with `VOICE_ECHO_CANCELLER=off`, to measure what the echo does without it.
fn cancels_echo() -> bool {
    !(cfg!(feature = "e2e-tests")
        && std::env::var("VOICE_ECHO_CANCELLER").is_ok_and(|value| value == "off"))
}

/// Starts hearing the microphone: `heard` gets 40 ms of it at a time, as
/// 16-bit little-endian samples at 16 kHz, without what the speaker played.
/// Resolves with the id to close it by.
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

/// Opens the speaker: `news` hears when it talks and how loud. Resolves
/// with the id to close it by.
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

/// Plays the body, 32-bit float samples in the machine's byte order, at the
/// rate in the `voice-rate` header, after what is playing.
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

/// Stops playing at once.
#[tauri::command]
pub fn stop_playing_voice(sound: State<'_, VoiceSound>) {
    sound.stop_playing();
}

#[tauri::command]
pub fn close_speaker(sound: State<'_, VoiceSound>, id: u32) {
    sound.close_speaker(id);
}
