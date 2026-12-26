//! ElevenLabs charges the time a talk is connected and the text its model reads and writes,
//! but says neither: the time is measured here, and the text guessed from what passes by.

use std::time::Instant;

use serde::Deserialize;

use crate::models::{ESTIMATED_BYTES_PER_TOKEN, VOICE_MODEL, VoiceUsage};

#[derive(Deserialize)]
#[serde(tag = "type")]
enum ModelEvent {
    #[serde(rename = "conversation.item.input_audio_transcription.completed")]
    PersonSaid {
        #[serde(default)]
        transcript: String,
    },
    #[serde(rename = "response.created")]
    ResponseBegan,
    #[serde(rename = "response.output_audio_transcript.delta")]
    ModelSaid {
        #[serde(default)]
        delta: String,
    },
    #[serde(rename = "response.function_call_arguments.done")]
    ModelCalled {
        #[serde(default)]
        arguments: String,
    },
    #[serde(other)]
    Other,
}

pub(crate) struct TalkMeter {
    began_at: Instant,
    /// Each response reads all of it again.
    conversation_bytes: u64,
    read_bytes: u64,
    written_bytes: u64,
    charged_credits: u64,
}

impl TalkMeter {
    pub fn start() -> Self {
        TalkMeter {
            began_at: Instant::now(),
            conversation_bytes: 0,
            read_bytes: 0,
            written_bytes: 0,
            charged_credits: 0,
        }
    }

    pub fn add_to_conversation(&mut self, text: &str) {
        self.conversation_bytes += text.len() as u64;
    }

    pub fn model_sent(&mut self, event: &str) {
        match serde_json::from_str(event) {
            Ok(ModelEvent::PersonSaid { transcript }) => self.add_to_conversation(&transcript),
            Ok(ModelEvent::ResponseBegan) => self.read_bytes += self.conversation_bytes,
            Ok(ModelEvent::ModelSaid { delta: text })
            | Ok(ModelEvent::ModelCalled { arguments: text }) => {
                self.written_bytes += text.len() as u64;
                self.conversation_bytes += text.len() as u64;
            }
            Ok(ModelEvent::Other) | Err(_) => {}
        }
    }

    pub fn usage(&self) -> VoiceUsage {
        VoiceUsage {
            connected: self.began_at.elapsed(),
            input_tokens: self.read_bytes.div_ceil(ESTIMATED_BYTES_PER_TOKEN),
            output_tokens: self.written_bytes.div_ceil(ESTIMATED_BYTES_PER_TOKEN),
        }
    }

    /// Counts them as charged from then on.
    pub fn take_uncharged_credits(&mut self) -> u64 {
        let all = VOICE_MODEL.credits_for(&self.usage());
        let not_charged = all.saturating_sub(self.charged_credits);
        self.charged_credits = all;
        not_charged
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    fn talk_of(minutes: u64) -> TalkMeter {
        TalkMeter {
            began_at: Instant::now() - Duration::from_secs(60 * minutes),
            ..TalkMeter::start()
        }
    }

    #[test]
    fn a_minute_costs_eight_cents_once_whoever_speaks() {
        let mut talk = talk_of(3);
        let credits = talk.take_uncharged_credits();
        assert!((2400..=2401).contains(&credits), "{credits}");
        assert!(talk.take_uncharged_credits() <= 1);
    }

    #[test]
    fn each_response_reads_the_conversation_again() {
        let mut talk = TalkMeter::start();
        talk.add_to_conversation(&"a".repeat(400));
        let said = r#"{"type":"response.output_audio_transcript.delta","delta":"aaaaaaaa"}"#;
        for event in [r#"{"type":"response.created"}"#, said] {
            talk.model_sent(event);
        }
        talk.model_sent(
            r#"{"type":"conversation.item.input_audio_transcription.completed","transcript":"aaaa"}"#,
        );
        talk.model_sent(r#"{"type":"response.created"}"#);
        talk.model_sent(r#"{"type":"response.output_audio.delta","delta":"AAAAAAAAAAAA"}"#);
        talk.model_sent("not JSON");

        let usage = talk.usage();
        assert_eq!(usage.input_tokens, (400 + 412) / 4);
        assert_eq!(usage.output_tokens, 2);
    }
}
