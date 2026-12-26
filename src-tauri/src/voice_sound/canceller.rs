use webrtc_audio_processing::Processor;
use webrtc_audio_processing::config::{
    Config, EchoCanceller, GainController, GainController2, HighPassFilter, NoiseSuppression,
};

use super::resampler::Resampler;

/// The rate the canceller works at, and the voice models listen at.
pub const RATE: u32 = 16_000;
/// WebRTC's audio processing takes 10 ms at a time.
const FRAME: usize = (RATE / 100) as usize;

/// WebRTC's audio processing, as a browser runs it on a call: it takes the
/// echo of what was played out of what the microphone heard, and evens out
/// the noise and the loudness that are left.
pub struct Canceller {
    processor: Processor,
    played: Vec<f32>,
    played_rate: u32,
    played_resampler: Resampler,
    heard: Vec<f32>,
}

impl Canceller {
    /// `cancels_echo` is false only to measure what the echo does without it.
    pub fn new(cancels_echo: bool) -> Result<Self, String> {
        let processor = Processor::new(RATE).map_err(|error| error.to_string())?;
        processor.set_config(Config {
            echo_canceller: cancels_echo.then(EchoCanceller::default),
            noise_suppression: Some(NoiseSuppression::default()),
            gain_controller: Some(GainController::GainController2(GainController2 {
                adaptive_digital: Some(Default::default()),
                ..Default::default()
            })),
            high_pass_filter: Some(HighPassFilter::default()),
            ..Default::default()
        });
        Ok(Canceller {
            processor,
            played: Vec::new(),
            played_rate: RATE,
            played_resampler: Resampler::new(RATE, RATE),
            heard: Vec::new(),
        })
    }

    /// What the speaker just played, at `rate`: the echo to listen for.
    pub fn take_played_sound(&mut self, rate: u32, sound: &[f32]) {
        if sound.is_empty() {
            return;
        }
        if rate != self.played_rate {
            self.played_rate = rate;
            self.played_resampler = Resampler::new(rate, RATE);
        }
        self.played_resampler.push(sound, &mut self.played);
        let whole = self.played.len() / FRAME * FRAME;
        for frame in self.played[..whole].chunks(FRAME) {
            if let Err(error) = self.processor.analyze_render_frame([frame]) {
                log::warn!("The echo canceller could not take what was played: {error}");
            }
        }
        self.played.drain(..whole);
    }

    /// What the microphone heard, at `RATE`, after what was played until
    /// now: adds it to `out` without the echo, in whole frames, keeping back
    /// what does not fill one yet.
    pub fn remove_echo(&mut self, sound: &[f32], out: &mut Vec<f32>) {
        self.heard.extend_from_slice(sound);
        let whole = self.heard.len() / FRAME * FRAME;
        for frame in self.heard[..whole].chunks_mut(FRAME) {
            if let Err(error) = self.processor.process_capture_frame([&mut *frame]) {
                log::warn!("The echo canceller could not clean what was heard: {error}");
            }
            out.extend_from_slice(frame);
        }
        self.heard.drain(..whole);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Something like a voice: tones that change every 200 ms, never the
    /// same twice, at the model's rate.
    fn voice(rate: u32, seconds: f32) -> Vec<f32> {
        let mut seed = 7u32;
        let mut pitch = 200.0;
        (0..(rate as f32 * seconds) as usize)
            .map(|i| {
                if i % (rate as usize / 5) == 0 {
                    seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                    pitch = 150.0 + (seed >> 16) as f32 % 400.0;
                }
                let t = i as f32 / rate as f32;
                let tau = std::f32::consts::TAU;
                0.3 * (t * pitch * tau).sin() + 0.15 * (t * pitch * 2.0 * tau).sin()
            })
            .collect()
    }

    fn rms(sound: &[f32]) -> f32 {
        (sound.iter().map(|s| s * s).sum::<f32>() / sound.len() as f32).sqrt()
    }

    /// Plays `seconds` of a voice at 24 kHz and hears it back 60 ms later at
    /// half its loudness, as a room would, and nothing else; returns how
    /// loud the last second of what was heard is once cleaned.
    fn echo_left(cancels_echo: bool, seconds: f32) -> f32 {
        let played = voice(24_000, seconds);
        let mut heard_echo = Resampler::new(24_000, RATE);
        let mut echo = vec![0.0; (RATE as f32 * 0.06) as usize];
        heard_echo.push(&played, &mut echo);
        let mut canceller = Canceller::new(cancels_echo).unwrap();
        let mut cleaned = Vec::new();
        // 20 ms at a time from both, as the sound devices hand them over.
        for (played, heard) in played.chunks(480).zip(echo.chunks(320)) {
            canceller.take_played_sound(24_000, played);
            let heard: Vec<f32> = heard.iter().map(|s| s * 0.5).collect();
            canceller.remove_echo(&heard, &mut cleaned);
        }
        rms(&cleaned[cleaned.len() - RATE as usize..])
    }

    #[test]
    fn what_was_played_is_not_heard_back() {
        let with = echo_left(true, 8.0);
        let without = echo_left(false, 8.0);
        assert!(
            with < without / 10.0,
            "with the canceller {with}, without {without}"
        );
    }

    #[test]
    fn what_was_heard_comes_out_in_whole_frames() {
        let mut canceller = Canceller::new(true).unwrap();
        let mut out = Vec::new();
        canceller.remove_echo(&[0.0; 250], &mut out);
        assert_eq!(out.len(), 160);
        canceller.remove_echo(&[0.0; 70], &mut out);
        assert_eq!(out.len(), 320);
    }
}
