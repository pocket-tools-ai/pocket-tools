use rubato::audioadapter_buffers::direct::InterleavedSlice;
use rubato::{Fft, FixedSync, Resampler as _};

/// Turns one channel of sound from one rate into another, in pieces of any
/// length. Between equal rates it hands the sound on as it is.
pub struct Resampler {
    fft: Option<Fft<f32>>,
    waiting: Vec<f32>,
    resampled: Vec<f32>,
}

impl Resampler {
    pub fn new(from_rate: u32, to_rate: u32) -> Self {
        // Fed 10 ms at a time, the delay it adds stays near that.
        let fft = (from_rate != to_rate).then(|| {
            Fft::new(
                from_rate as usize,
                to_rate as usize,
                (from_rate / 100) as usize,
                1,
                FixedSync::Input,
            )
            .expect("both rates are positive")
        });
        let resampled = vec![0.0; fft.as_ref().map_or(0, |fft| fft.output_frames_max())];
        Resampler {
            fft,
            waiting: Vec::new(),
            resampled,
        }
    }

    /// Adds what `sound` becomes at the new rate to `out`. What is too short
    /// to resample yet waits for the next piece.
    pub fn push(&mut self, sound: &[f32], out: &mut Vec<f32>) {
        let Some(fft) = &mut self.fft else {
            out.extend_from_slice(sound);
            return;
        };
        self.waiting.extend_from_slice(sound);
        let mut start = 0;
        loop {
            let needed = fft.input_frames_next();
            if self.waiting.len() - start < needed {
                break;
            }
            let input = InterleavedSlice::new(&self.waiting[start..start + needed], 1, needed)
                .expect("the slice holds the frames");
            let capacity = self.resampled.len();
            let mut output = InterleavedSlice::new_mut(&mut self.resampled, 1, capacity)
                .expect("the buffer holds the frames");
            let (read, written) = fft
                .process_into_buffer(&input, &mut output, None)
                .expect("the buffers are the sizes it asked for");
            out.extend_from_slice(&self.resampled[..written]);
            start += read;
        }
        self.waiting.drain(..start);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(rate: u32, hz: f32, seconds: f32) -> Vec<f32> {
        (0..(rate as f32 * seconds) as usize)
            .map(|i| (i as f32 / rate as f32 * hz * std::f32::consts::TAU).sin() * 0.5)
            .collect()
    }

    #[test]
    fn equal_rates_hand_the_sound_on() {
        let mut resampler = Resampler::new(16_000, 16_000);
        let mut out = Vec::new();
        resampler.push(&[0.1, 0.2, 0.3], &mut out);
        assert_eq!(out, vec![0.1, 0.2, 0.3]);
    }

    #[test]
    fn a_second_in_odd_pieces_comes_out_as_a_second_at_the_new_rate() {
        let sound = tone(48_000, 440.0, 1.0);
        let mut resampler = Resampler::new(48_000, 16_000);
        let mut out = Vec::new();
        for piece in sound.chunks(333) {
            resampler.push(piece, &mut out);
        }
        assert_eq!(out.len(), 16_000);
        // Still the tone: as loud, once past the resampler's delay.
        let rms =
            (out[2000..].iter().map(|s| s * s).sum::<f32>() / (out.len() - 2000) as f32).sqrt();
        assert!((rms - 0.5 / 2f32.sqrt()).abs() < 0.02, "rms {rms}");
    }
}
