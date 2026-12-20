//! The models, each with what its tokens cost: they change here, without a
//! new app. A credit is a hundredth of a cent of what the models cost us; a
//! price is what a provider lists, in dollars for a million tokens.

use serde::Deserialize;
use serde_json::Value;

const CREDITS_PER_DOLLAR: f64 = 10_000.0;

fn credits(dollars_for_a_million_times_tokens: f64) -> u64 {
    (dollars_for_a_million_times_tokens / 1_000_000.0 * CREDITS_PER_DOLLAR).ceil() as u64
}

fn count(usage: &Value, field: &str) -> f64 {
    usage.get(field).and_then(Value::as_f64).unwrap_or(0.0)
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct CodingModel {
    pub name: &'static str,
    input: f64,
    cache_write: f64,
    cache_read: f64,
    output: f64,
    /// In dollars for each search, not for a million.
    web_search: f64,
}

/// The cache is written for five minutes.
pub(crate) const CODING: CodingModel = CodingModel {
    name: "claude-sonnet-5-5",
    input: 2.0,
    cache_write: 2.5,
    cache_read: 0.1,
    output: 10.0,
    web_search: 0.01,
};

pub(crate) const VOICE: VoiceModel = VoiceModel {
    name: "gemini-3.8-live",
    text_in: 0.75,
    audio_in: 3.0,
    text_out: 4.5,
    audio_out: 12.0,
};

/// As the Messages API reports it, under `usage`.
#[derive(Clone, Copy, Debug, Default, Deserialize)]
pub(crate) struct CodingUsage {
    pub input_tokens: u64,
    #[serde(default)]
    pub cache_creation_input_tokens: Option<u64>,
    #[serde(default)]
    pub cache_read_input_tokens: Option<u64>,
    pub output_tokens: u64,
    #[serde(default)]
    pub server_tool_use: ServerToolUse,
}

/// What the provider's own tools did for a call, besides the tokens.
#[derive(Clone, Copy, Debug, Default, Deserialize)]
pub(crate) struct ServerToolUse {
    #[serde(default)]
    pub web_search_requests: u64,
}

impl CodingModel {
    fn dollars_for_a_million_times(&self, usage: &CodingUsage) -> f64 {
        usage.input_tokens as f64 * self.input
            + usage.cache_creation_input_tokens.unwrap_or(0) as f64 * self.cache_write
            + usage.cache_read_input_tokens.unwrap_or(0) as f64 * self.cache_read
            + usage.output_tokens as f64 * self.output
            + usage.server_tool_use.web_search_requests as f64 * self.web_search * 1_000_000.0
    }

    pub(crate) fn credits_for(&self, usage: &CodingUsage) -> u64 {
        credits(self.dollars_for_a_million_times(usage))
    }

    /// The most output tokens `credits` pay for, on top of what `reading`
    /// costs.
    pub(crate) fn most_output_for(&self, credits: u64, reading: &CodingUsage) -> u64 {
        let affordable = credits as f64 / CREDITS_PER_DOLLAR * 1_000_000.0
            - self.dollars_for_a_million_times(reading);
        (affordable / self.output).floor().max(0.0) as u64
    }
}

/// Sound costs more than text.
#[derive(Clone, Copy, Debug)]
pub(crate) struct VoiceModel {
    pub name: &'static str,
    text_in: f64,
    audio_in: f64,
    text_out: f64,
    audio_out: f64,
}

/// How many of the tokens counted in `details` were sound.
fn audio(usage: &Value, details: &str) -> f64 {
    let modalities = usage.get(details).and_then(Value::as_array);
    let audio = modalities
        .into_iter()
        .flatten()
        .filter(|one| one["modality"] == "AUDIO");
    audio.map(|one| count(one, "tokenCount")).sum()
}

impl VoiceModel {
    /// The credits the tokens in one `usageMetadata` of the Live API cost.
    pub(crate) fn credits_for(&self, usage: &Value) -> u64 {
        let audio_in = audio(usage, "promptTokensDetails");
        let audio_out = audio(usage, "responseTokensDetails");
        let all_in = count(usage, "promptTokenCount") + count(usage, "toolUsePromptTokenCount");
        let all_out = count(usage, "responseTokenCount") + count(usage, "thoughtsTokenCount");
        credits(
            audio_in * self.audio_in
                + (all_in - audio_in).max(0.0) * self.text_in
                + audio_out * self.audio_out
                + (all_out - audio_out).max(0.0) * self.text_out,
        )
    }
}
