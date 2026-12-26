//! A credit is a hundredth of a cent of what the models cost us; prices are in dollars for a
//! million tokens.

use std::time::Duration;

use serde::Deserialize;

// What a call reads is only known afterwards, and what a cut-off call or a talk wrote is
// never said: both are guessed from their size. A guess of what is read is priced as
// written to the cache, the dearest way to read.
pub(crate) const ESTIMATED_BYTES_PER_TOKEN: u64 = 4;

const CREDITS_PER_DOLLAR: f64 = 10_000.0;

fn credits(dollars_for_a_million_times_tokens: f64) -> u64 {
    (dollars_for_a_million_times_tokens / 1_000_000.0 * CREDITS_PER_DOLLAR).ceil() as u64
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

/// `cache_write` is the price of the five-minute cache.
pub(crate) const CODING: CodingModel = CodingModel {
    name: "claude-sonnet-5-6",
    input: 2.0,
    cache_write: 2.5,
    cache_read: 0.1,
    output: 10.0,
    web_search: 0.01,
};

pub(crate) const VOICE: VoiceModel = VoiceModel {
    name: "eleven_realtime_v1_mini",
    minute: 0.08,
    input: 0.2,
    output: 6.0,
};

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

    pub(crate) fn max_output_tokens_for(&self, credits: u64, reading: &CodingUsage) -> u64 {
        let affordable = credits as f64 / CREDITS_PER_DOLLAR * 1_000_000.0
            - self.dollars_for_a_million_times(reading);
        (affordable / self.output).floor().max(0.0) as u64
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct VoiceModel {
    pub name: &'static str,
    /// In dollars for each minute, not for a million.
    minute: f64,
    input: f64,
    output: f64,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct VoiceUsage {
    pub connected: Duration,
    pub input_tokens: u64,
    pub output_tokens: u64,
}

impl VoiceModel {
    pub(crate) fn credits_for(&self, usage: &VoiceUsage) -> u64 {
        credits(
            usage.connected.as_secs_f64() / 60.0 * self.minute * 1_000_000.0
                + usage.input_tokens as f64 * self.input
                + usage.output_tokens as f64 * self.output,
        )
    }
}
