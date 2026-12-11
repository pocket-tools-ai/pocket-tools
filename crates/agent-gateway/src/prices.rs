//! What a call costs. A credit is a hundredth of a cent of what the models
//! cost us; a price is what a provider lists, in dollars for a million
//! tokens.

use serde_json::Value;

const CREDITS_PER_DOLLAR: f64 = 10_000.0;

fn credits(dollars_for_a_million_times_tokens: f64) -> u64 {
    (dollars_for_a_million_times_tokens / 1_000_000.0 * CREDITS_PER_DOLLAR).ceil() as u64
}

fn count(usage: &Value, field: &str) -> f64 {
    usage.get(field).and_then(Value::as_f64).unwrap_or(0.0)
}

/// What the coding model's tokens cost.
#[derive(Clone, Copy, Debug)]
pub struct CodingPrices {
    pub input: f64,
    pub cache_write: f64,
    pub cache_read: f64,
    pub output: f64,
}

impl CodingPrices {
    /// The credits one answer of the Messages API cost.
    pub(crate) fn of(&self, answer: &Value) -> u64 {
        let usage = &answer["usage"];
        credits(
            count(usage, "input_tokens") * self.input
                + count(usage, "cache_creation_input_tokens") * self.cache_write
                + count(usage, "cache_read_input_tokens") * self.cache_read
                + count(usage, "output_tokens") * self.output,
        )
    }
}

/// What the voice model's tokens cost: sound costs more than text.
#[derive(Clone, Copy, Debug)]
pub struct VoicePrices {
    pub text_in: f64,
    pub audio_in: f64,
    pub text_out: f64,
    pub audio_out: f64,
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

impl VoicePrices {
    /// The credits the tokens in one `usageMetadata` of the Live API cost.
    pub(crate) fn of(&self, usage: &Value) -> u64 {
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
