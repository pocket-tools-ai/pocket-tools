//! The tool editor's voice on Linux plays the model and hears the microphone
//! here, not in the webview: WebKitGTK cancels no echo, so the model would
//! hear itself and stop talking. Owning both ends, the app hands WebRTC's
//! echo canceller exactly what the speaker played.

mod canceller;
mod resampler;

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread::JoinHandle;
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SampleFormat, SizedSample, StreamConfig, SupportedStreamConfig};

use canceller::Canceller;
pub use canceller::RATE as MICROPHONE_RATE;
use resampler::Resampler;

/// What the microphone sends on at a time: 40 ms.
const CHUNK: usize = (MICROPHONE_RATE / 25) as usize;
/// The rate the voice model talks at, which the speaker asks the system for.
const VOICE_RATE: u32 = 24_000;
/// How often the page hears how loud the speaker is, while it talks.
const NEWS_EVERY: Duration = Duration::from_millis(40);
/// What the speaker played and no microphone took yet is kept this long.
const PLAYED_KEPT_SECONDS: usize = 1;

/// The microphone and the speaker of the tool editor's voice: one of each at
/// a time, opened by the page, which gets an id to close it by.
#[derive(Default)]
pub struct VoiceSound {
    played: Arc<Played>,
    microphone: Mutex<Option<(u32, HeldStream)>>,
    speaker: Mutex<Option<(u32, Speaker)>>,
    last_id: AtomicU32,
}

/// What the speaker played, for the microphone to take its echo out.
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

/// How the speaker is doing, as the page hears it.
#[derive(Clone, Copy, serde::Serialize)]
pub struct SpeakerNews {
    pub speaking: bool,
    /// How loud it plays now, from 0 to 1.
    pub level: f32,
}

impl VoiceSound {
    /// Starts hearing the default microphone: `heard` is called with each
    /// 40 ms of it, as 16-bit little-endian samples at `MICROPHONE_RATE`,
    /// without what the speaker played.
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
            let chosen = choose_config(supported, default, MICROPHONE_RATE);
            let config = stream_config(&chosen);
            let channels = config.channels as usize;
            let rate = config.sample_rate;
            log::info!("The voice hears {} at {config:?}", described(&device));
            let mut resampler = Resampler::new(rate, MICROPHONE_RATE);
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
                // Ends once the stream is dropped, and with it the sender.
                while let Ok(heard_now) = captured.recv() {
                    let played_now: Vec<f32> = played.sound.lock().unwrap().drain(..).collect();
                    canceller.take_played_sound(played.rate.load(Ordering::Relaxed), &played_now);
                    canceller.remove_echo(&heard_now, &mut cleaned);
                    while cleaned.len() >= CHUNK {
                        heard(pcm16(cleaned.drain(..CHUNK)));
                    }
                }
            })
            .map_err(|error| error.to_string())?;
        let id = self.last_id.fetch_add(1, Ordering::Relaxed) + 1;
        *self.microphone.lock().unwrap() = Some((id, stream));
        Ok(id)
    }

    /// Stops hearing the microphone, if `id` is the one still open.
    pub fn close_microphone(&self, id: u32) {
        let mut microphone = self.microphone.lock().unwrap();
        if microphone.as_ref().is_some_and(|(open, _)| *open == id) {
            *microphone = None;
        }
    }

    /// Opens the default speaker, silent until it is given something to
    /// play: `news` is called whenever it starts or stops talking, and as
    /// it talks, with how loud it is.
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

    /// Plays `sound` at `rate` after what the speaker is playing.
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

    /// Stops playing at once: the person talked over the model.
    pub fn stop_playing(&self) {
        if let Some((_, speaker)) = self.speaker.lock().unwrap().as_ref() {
            speaker.queue.lock().unwrap().clear();
            speaker.speaking.store(false, Ordering::Relaxed);
        }
    }

    /// Closes the speaker, if `id` is the one still open.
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

/// The device's configuration closest to one channel at `rate`, in samples
/// this file can read and write; else the device's own.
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

/// Asks for 20 ms buffers where the device lets it choose, so the echo
/// canceller hears what was played soon after.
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

/// How loud `sound` is, from 0 to 1, as the page's own measure has it:
/// speech reaches the top, a quiet room stays near the bottom.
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

/// A cpal stream, which may not leave the thread it was made on: it lives on
/// a thread of its own until this is dropped.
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

/// Tells the page how the speaker is every `NEWS_EVERY` while it talks, and
/// once as it stops, until dropped.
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
