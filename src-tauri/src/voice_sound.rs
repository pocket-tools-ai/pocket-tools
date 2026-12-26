//! WebKitGTK cancels no echo, so on Linux the app plays the model and hears the microphone itself:
//! owning both ends, it hands WebRTC's echo canceller exactly what the speaker played.

mod canceller;
mod resampler;

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread::JoinHandle;
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SampleFormat, SizedSample, StreamConfig, SupportedStreamConfig};

use canceller::{Canceller, RATE as CANCELLER_RATE};
use resampler::Resampler;

/// ElevenLabs refuses any other rate. The canceller works at its own, where
/// it takes the echo out best.
pub const MICROPHONE_RATE: u32 = 24_000;
/// 40 ms.
const CHUNK: usize = (MICROPHONE_RATE / 25) as usize;
const VOICE_RATE: u32 = 24_000;
const NEWS_EVERY: Duration = Duration::from_millis(40);
/// For a microphone to take.
const PLAYED_KEPT_SECONDS: usize = 1;

#[derive(Default)]
pub struct VoiceSound {
    played: Arc<Played>,
    microphone: Mutex<Option<(u32, HeldStream)>>,
    speaker: Mutex<Option<(u32, Speaker)>>,
    last_id: AtomicU32,
}

#[derive(Default)]
struct Played {
    rate: AtomicU32,
    sound: Mutex<VecDeque<f32>>,
}

struct Speaker {
    queue: Arc<Mutex<VecDeque<f32>>>,
    rate: u32,
    resamplers: Vec<(u32, Resampler)>,
    speaking: Arc<AtomicBool>,
    _stream: HeldStream,
    _news: Watcher,
}

#[derive(Clone, Copy, serde::Serialize)]
pub struct SpeakerNews {
    pub speaking: bool,
    /// From 0 to 1.
    pub level: f32,
}

impl VoiceSound {
    /// `heard` gets 40 ms at a time, as 16-bit little-endian samples at `MICROPHONE_RATE`.
    pub fn open_microphone(
        &self,
        cancels_echo: bool,
        heard: impl Fn(Vec<u8>) + Send + 'static,
    ) -> Result<u32, String> {
        let mut canceller = Canceller::new(cancels_echo)?;
        let (sender, captured) = mpsc::channel::<Vec<f32>>();
        let stream = HeldStream::hold(move || {
            let device = cpal::default_host()
                .default_input_device()
                .ok_or("there is no microphone")?;
            let supported = device
                .supported_input_configs()
                .map_err(|error| error.to_string())?;
            let default = device
                .default_input_config()
                .map_err(|error| error.to_string())?;
            let chosen = choose_config(supported, default, CANCELLER_RATE);
            let config = stream_config(&chosen);
            let channels = config.channels as usize;
            let rate = config.sample_rate;
            log::info!("The voice hears {} at {config:?}", described(&device));
            let mut resampler = Resampler::new(rate, CANCELLER_RATE);
            let on_sound = move |mono: &[f32]| {
                let mut at_rate = Vec::with_capacity(mono.len());
                resampler.push(mono, &mut at_rate);
                let _ = sender.send(at_rate);
            };
            match chosen.sample_format() {
                SampleFormat::F32 => input_stream::<f32>(&device, &config, channels, on_sound),
                SampleFormat::I16 => input_stream::<i16>(&device, &config, channels, on_sound),
                other => Err(format!("the microphone gives {other} samples")),
            }
        })?;
        self.played.sound.lock().unwrap().clear();
        let played = self.played.clone();
        std::thread::Builder::new()
            .name("voice microphone".into())
            .spawn(move || {
                let mut cleaned = Vec::new();
                let mut to_model_rate = Resampler::new(CANCELLER_RATE, MICROPHONE_RATE);
                let mut at_model_rate = Vec::new();
                // Ends once the stream is dropped, and with it the sender.
                while let Ok(heard_now) = captured.recv() {
                    let played_now: Vec<f32> = played.sound.lock().unwrap().drain(..).collect();
                    canceller.take_played_sound(played.rate.load(Ordering::Relaxed), &played_now);
                    canceller.remove_echo(&heard_now, &mut cleaned);
                    to_model_rate.push(&cleaned, &mut at_model_rate);
                    cleaned.clear();
                    while at_model_rate.len() >= CHUNK {
                        heard(pcm16(at_model_rate.drain(..CHUNK)));
                    }
                }
            })
            .map_err(|error| error.to_string())?;
        let id = self.last_id.fetch_add(1, Ordering::Relaxed) + 1;
        *self.microphone.lock().unwrap() = Some((id, stream));
        Ok(id)
    }

    pub fn close_microphone(&self, id: u32) {
        let mut microphone = self.microphone.lock().unwrap();
        if microphone.as_ref().is_some_and(|(open, _)| *open == id) {
            *microphone = None;
        }
    }

    pub fn open_speaker(&self, news: impl Fn(SpeakerNews) + Send + 'static) -> Result<u32, String> {
        let queue = Arc::new(Mutex::new(VecDeque::<f32>::new()));
        let speaking = Arc::new(AtomicBool::new(false));
        let level = Arc::new(AtomicU32::new(0));
        let (rate_sender, rate_given) = mpsc::channel();
        let stream = {
            let queue = queue.clone();
            let speaking = speaking.clone();
            let level = level.clone();
            let played = self.played.clone();
            HeldStream::hold(move || {
                let device = cpal::default_host()
                    .default_output_device()
                    .ok_or("there is no speaker")?;
                let supported = device
                    .supported_output_configs()
                    .map_err(|error| error.to_string())?;
                let default = device
                    .default_output_config()
                    .map_err(|error| error.to_string())?;
                let chosen = choose_config(supported, default, VOICE_RATE);
                let config = stream_config(&chosen);
                let channels = config.channels as usize;
                let rate = config.sample_rate;
                log::info!("The voice plays on {} at {config:?}", described(&device));
                let _ = rate_sender.send(rate);
                played.rate.store(rate, Ordering::Relaxed);
                let fill = move |mono: &mut Vec<f32>, frames: usize| {
                    mono.clear();
                    {
                        let mut queue = queue.lock().unwrap();
                        let taken = frames.min(queue.len());
                        mono.extend(queue.drain(..taken));
                        if queue.is_empty() {
                            speaking.store(false, Ordering::Relaxed);
                        }
                    }
                    mono.resize(frames, 0.0);
                    level.store(loudness(mono).to_bits(), Ordering::Relaxed);
                    let mut kept = played.sound.lock().unwrap();
                    kept.extend(mono.iter().copied());
                    let most = rate as usize * PLAYED_KEPT_SECONDS;
                    if kept.len() > most {
                        let over = kept.len() - most;
                        kept.drain(..over);
                    }
                };
                match chosen.sample_format() {
                    SampleFormat::F32 => output_stream::<f32>(&device, &config, channels, fill),
                    SampleFormat::I16 => output_stream::<i16>(&device, &config, channels, fill),
                    other => Err(format!("the speaker takes {other} samples")),
                }
            })?
        };
        let rate = rate_given.recv().map_err(|error| error.to_string())?;
        let speaking_now = speaking.clone();
        let watcher = Watcher::start(
            move || SpeakerNews {
                speaking: speaking_now.load(Ordering::Relaxed),
                level: f32::from_bits(level.load(Ordering::Relaxed)),
            },
            news,
        );
        let id = self.last_id.fetch_add(1, Ordering::Relaxed) + 1;
        *self.speaker.lock().unwrap() = Some((
            id,
            Speaker {
                queue,
                rate,
                resamplers: Vec::new(),
                speaking,
                _stream: stream,
                _news: watcher,
            },
        ));
        Ok(id)
    }

    pub fn play(&self, sound: &[f32], rate: u32) -> Result<(), String> {
        let mut speaker = self.speaker.lock().unwrap();
        let (_, speaker) = speaker.as_mut().ok_or("the speaker is closed")?;
        let device_rate = speaker.rate;
        let resampler = match speaker
            .resamplers
            .iter()
            .position(|(from, _)| *from == rate)
        {
            Some(at) => &mut speaker.resamplers[at].1,
            None => {
                speaker
                    .resamplers
                    .push((rate, Resampler::new(rate, device_rate)));
                &mut speaker.resamplers.last_mut().unwrap().1
            }
        };
        let mut at_rate = Vec::with_capacity(sound.len() * device_rate as usize / rate as usize);
        resampler.push(sound, &mut at_rate);
        if !at_rate.is_empty() {
            speaker.queue.lock().unwrap().extend(at_rate);
            speaker.speaking.store(true, Ordering::Relaxed);
        }
        Ok(())
    }

    pub fn stop_playing(&self) {
        if let Some((_, speaker)) = self.speaker.lock().unwrap().as_ref() {
            speaker.queue.lock().unwrap().clear();
            speaker.speaking.store(false, Ordering::Relaxed);
        }
    }

    pub fn close_speaker(&self, id: u32) {
        let mut speaker = self.speaker.lock().unwrap();
        if speaker.as_ref().is_some_and(|(open, _)| *open == id) {
            *speaker = None;
        }
    }
}

fn described(device: &cpal::Device) -> String {
    device.description().map_or_else(
        |_| "an unnamed device".into(),
        |description| description.to_string(),
    )
}

fn choose_config(
    supported: impl Iterator<Item = cpal::SupportedStreamConfigRange>,
    default: SupportedStreamConfig,
    rate: u32,
) -> SupportedStreamConfig {
    supported
        .filter(|range| matches!(range.sample_format(), SampleFormat::F32 | SampleFormat::I16))
        .filter(|range| range.min_sample_rate() <= rate && rate <= range.max_sample_rate())
        .min_by_key(|range| (range.channels(), range.sample_format() != SampleFormat::F32))
        .map(|range| range.with_sample_rate(rate))
        .unwrap_or(default)
}

/// 20 ms buffers where the device allows them, so that the echo canceller hears what was played
/// soon after.
fn stream_config(chosen: &SupportedStreamConfig) -> StreamConfig {
    let mut config = chosen.config();
    let wanted = config.sample_rate / 50;
    if let cpal::SupportedBufferSize::Range { min, max } = chosen.buffer_size() {
        if (*min..=*max).contains(&wanted) {
            config.buffer_size = cpal::BufferSize::Fixed(wanted);
        }
    }
    config
}

fn input_stream<T>(
    device: &cpal::Device,
    config: &StreamConfig,
    channels: usize,
    mut on_sound: impl FnMut(&[f32]) + Send + 'static,
) -> Result<cpal::Stream, String>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let mut mono = Vec::new();
    device
        .build_input_stream::<T, _, _>(
            *config,
            move |data: &[T], _| {
                mono.clear();
                // The first channel only: averaging a stereo pair of
                // microphones would blur what one of them heard.
                mono.extend(
                    data.chunks(channels)
                        .map(|frame| f32::from_sample(frame[0])),
                );
                on_sound(&mono);
            },
            |error| log::warn!("The microphone failed: {error}"),
            None,
        )
        .map_err(|error| error.to_string())
}

fn output_stream<T>(
    device: &cpal::Device,
    config: &StreamConfig,
    channels: usize,
    mut fill: impl FnMut(&mut Vec<f32>, usize) + Send + 'static,
) -> Result<cpal::Stream, String>
where
    T: SizedSample + FromSample<f32>,
{
    let mut mono = Vec::new();
    device
        .build_output_stream::<T, _, _>(
            *config,
            move |data: &mut [T], _| {
                fill(&mut mono, data.len() / channels);
                for (frame, sample) in data.chunks_mut(channels).zip(mono.iter().copied()) {
                    frame.fill(T::from_sample(sample));
                }
            },
            |error| log::warn!("The speaker failed: {error}"),
            None,
        )
        .map_err(|error| error.to_string())
}

/// As the page's own measure has it: speech reaches 1, a quiet room stays near 0.
fn loudness(sound: &[f32]) -> f32 {
    if sound.is_empty() {
        return 0.0;
    }
    let rms = (sound.iter().map(|s| s * s).sum::<f32>() / sound.len() as f32).sqrt();
    (rms * 6.0).min(1.0)
}

fn pcm16(sound: impl Iterator<Item = f32>) -> Vec<u8> {
    sound
        .flat_map(|sample| ((sample.clamp(-1.0, 1.0) * 32767.0).round() as i16).to_le_bytes())
        .collect()
}

/// A cpal stream may not leave the thread it was made on, so it lives on one of its own.
struct HeldStream {
    stop: Option<mpsc::Sender<()>>,
    thread: Option<JoinHandle<()>>,
}

impl HeldStream {
    fn hold(
        build: impl FnOnce() -> Result<cpal::Stream, String> + Send + 'static,
    ) -> Result<Self, String> {
        let (ready_sender, ready) = mpsc::channel();
        let (stop, stopped) = mpsc::channel::<()>();
        let thread = std::thread::Builder::new()
            .name("voice sound".into())
            .spawn(move || {
                let stream = match build().and_then(|stream| {
                    stream.play().map_err(|error| error.to_string())?;
                    Ok(stream)
                }) {
                    Ok(stream) => stream,
                    Err(error) => {
                        let _ = ready_sender.send(Err(error));
                        return;
                    }
                };
                let _ = ready_sender.send(Ok(()));
                let _ = stopped.recv();
                drop(stream);
            })
            .map_err(|error| error.to_string())?;
        ready
            .recv()
            .map_err(|error| error.to_string())
            .and_then(|built| built)?;
        Ok(HeldStream {
            stop: Some(stop),
            thread: Some(thread),
        })
    }
}

impl Drop for HeldStream {
    fn drop(&mut self) {
        drop(self.stop.take());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

struct Watcher {
    stop: Arc<AtomicBool>,
}

impl Watcher {
    fn start(
        now: impl Fn() -> SpeakerNews + Send + 'static,
        tell: impl Fn(SpeakerNews) + Send + 'static,
    ) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        let _ = std::thread::Builder::new()
            .name("voice speaker news".into())
            .spawn(move || {
                let mut was_speaking = false;
                while !stopped.load(Ordering::Relaxed) {
                    let news = now();
                    if news.speaking || was_speaking {
                        tell(news);
                    }
                    was_speaking = news.speaking;
                    std::thread::sleep(NEWS_EVERY);
                }
            });
        Watcher { stop }
    }
}

impl Drop for Watcher {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}
