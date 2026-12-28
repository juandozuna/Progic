//! CPAL stream handles are not Send on every platform. A single worker owns
//! them for their lifetime, opening devices lazily, never during application boot.
use super::{
    media::{Audio, MAX_FRAMES},
    Frame, Player, Result,
};
use cpal::{
    traits::{DeviceTrait, HostTrait, StreamTrait},
    Device, FromSample, SampleFormat, SizedSample, Stream, StreamConfig,
};
use std::sync::{
    atomic::{AtomicBool, AtomicU32, Ordering},
    mpsc::{self, Sender},
    Arc, Mutex,
};

enum Command {
    Output(Sender<Result<u32>>),
    Record(Sender<Result<()>>),
    Finish(Sender<Result<Audio>>),
    Close(Sender<()>),
}

#[derive(Default)]
struct Capture {
    rate: u32,
    // Grow in chunks to avoid copying the existing take on the input thread.
    blocks: Vec<Vec<Frame>>,
    len: usize,
    fault: Option<String>,
}

impl Capture {
    fn push(&mut self, value: Frame) {
        if self.len >= MAX_FRAMES {
            return;
        }
        const BLOCK: usize = 16384;
        if self.len.is_multiple_of(BLOCK) {
            self.blocks.push(Vec::with_capacity(BLOCK));
        }
        if let Some(block) = self.blocks.last_mut() {
            block.push(value);
        }
        self.len += 1;
    }

    fn take(&mut self) -> Result<Audio> {
        if self.len == 0 {
            return Err(self.fault.take().unwrap_or_else(|| "No microphone samples captured. Check input permissions and the default input device.".into()));
        }
        let mut frames = Vec::with_capacity(self.len);
        for block in self.blocks.drain(..) {
            frames.extend(block);
        }
        self.len = 0;
        Ok(Audio {
            rate: self.rate,
            frames,
        })
    }
}

#[derive(Default)]
struct Health {
    error: Mutex<Option<String>>,
    output_bad: AtomicBool,
    pub input_peak: AtomicU32,
}

pub(super) struct Devices {
    commands: Sender<Command>,
    health: Arc<Health>,
}

impl Devices {
    pub fn new(player: Arc<Mutex<Player>>) -> Self {
        let (commands, rx) = mpsc::channel();
        let health = Arc::new(Health::default());
        let shared = health.clone();
        std::thread::spawn(move || {
            let mut output = None;
            let mut input = None;
            while let Ok(cmd) = rx.recv() {
                match cmd {
                    Command::Output(tx) => {
                        if shared.output_bad.swap(false, Ordering::Relaxed) {
                            output = None;
                        }
                        let result = if let Some((_, rate)) = output.as_ref() {
                            Ok(*rate)
                        } else {
                            open_output(player.clone(), shared.clone()).map(|(stream, rate)| {
                                output = Some((stream, rate));
                                rate
                            })
                        };
                        let _ = tx.send(result);
                    }
                    Command::Record(tx) => {
                        let result = if input.is_some() {
                            Err("Already recording".into())
                        } else {
                            open_input(shared.clone()).map(|device| {
                                input = Some(device);
                            })
                        };
                        let _ = tx.send(result);
                    }
                    Command::Finish(tx) => {
                        let result = if let Some((stream, capture)) = input.take() {
                            drop(stream);
                            let result = capture
                                .lock()
                                .map_err(|e| e.to_string())
                                .and_then(|mut c| c.take());
                            result
                        } else {
                            Err("Recording has not started".into())
                        };
                        let _ = tx.send(result);
                    }
                    Command::Close(tx) => {
                        input = None;
                        output = None;
                        let _ = tx.send(());
                    }
                }
            }
        });
        Self { commands, health }
    }

    fn send<T>(&self, command: impl FnOnce(Sender<T>) -> Command) -> Result<T> {
        let (tx, rx) = mpsc::channel();
        self.commands
            .send(command(tx))
            .map_err(|_| "Audio worker stopped")?;
        rx.recv().map_err(|_| "Audio worker stopped".into())
    }
    pub fn output(&self) -> Result<u32> {
        self.send(Command::Output)?
    }
    pub fn record(&self) -> Result<()> {
        self.send(Command::Record)?
    }
    pub fn finish(&self) -> Result<Audio> {
        self.send(Command::Finish)?
    }
    pub fn close(&self) -> Result<()> {
        self.send(Command::Close)
    }
    pub fn peak(&self) -> f32 {
        f32::from_bits(self.health.input_peak.swap(0, Ordering::Relaxed))
    }
    pub fn error(&self) -> Option<String> {
        self.health.error.lock().ok()?.take()
    }
}

macro_rules! choose_format {
    ($format:expr, $build:ident, $($arg:expr),*) => {
        match $format {
            SampleFormat::F32 => $build::<f32>($($arg),*),
            SampleFormat::I16 => $build::<i16>($($arg),*),
            SampleFormat::U16 => $build::<u16>($($arg),*),
            SampleFormat::I32 => $build::<i32>($($arg),*),
            SampleFormat::F64 => $build::<f64>($($arg),*),
            other => Err(format!("Unsupported device sample format: {other}")),
        }
    };
}

fn open_output(player: Arc<Mutex<Player>>, health: Arc<Health>) -> Result<(Stream, u32)> {
    let device = cpal::default_host()
        .default_output_device()
        .ok_or("No default audio output device")?;
    let format = device.default_output_config().map_err(|e| e.to_string())?;
    let cfg = format.config();
    let stream = choose_format!(
        format.sample_format(),
        output_stream,
        device,
        &cfg,
        player,
        health
    )?;
    stream.play().map_err(|e| e.to_string())?;
    Ok((stream, cfg.sample_rate.0))
}

fn output_stream<T: SizedSample + FromSample<f32>>(
    device: Device,
    cfg: &StreamConfig,
    player: Arc<Mutex<Player>>,
    health: Arc<Health>,
) -> Result<Stream> {
    let channels = cfg.channels as usize;
    let failed = player.clone();
    device
        .build_output_stream(
            cfg,
            move |output: &mut [T], _| {
                output.fill(T::EQUILIBRIUM);
                // Don't block the realtime callback on a UI update.
                let Ok(mut player) = player.try_lock() else {
                    return;
                };
                if !player.playing && player.preview.is_none() {
                    return;
                }
                for frame in output.chunks_exact_mut(channels) {
                    let [left, right] = player.next();
                    if channels == 1 {
                        frame[0] = T::from_sample((left + right) * 0.5);
                    } else {
                        frame[0] = T::from_sample(left);
                        frame[1] = T::from_sample(right);
                    }
                }
            },
            move |e| {
                if let Ok(mut state) = failed.lock() {
                    state.playing = false;
                }
                health.output_bad.store(true, Ordering::Relaxed);
                if let Ok(mut message) = health.error.lock() {
                    *message = Some(format!("Audio output stopped: {e}"));
                }
            },
            None,
        )
        .map_err(|e| e.to_string())
}

fn open_input(health: Arc<Health>) -> Result<(Stream, Arc<Mutex<Capture>>)> {
    let device = cpal::default_host()
        .default_input_device()
        .ok_or("No default audio input device")?;
    let format = device.default_input_config().map_err(|e| e.to_string())?;
    let cfg = format.config();
    let capture = Arc::new(Mutex::new(Capture {
        rate: cfg.sample_rate.0,
        ..Default::default()
    }));
    let stream = choose_format!(
        format.sample_format(),
        input_stream,
        device,
        &cfg,
        capture.clone(),
        health
    )?;
    stream
        .play()
        .map_err(|e| format!("Check microphone access: {e}"))?;
    Ok((stream, capture))
}

fn input_stream<T: SizedSample>(
    device: Device,
    cfg: &StreamConfig,
    capture: Arc<Mutex<Capture>>,
    health: Arc<Health>,
) -> Result<Stream>
where
    f32: FromSample<T>,
{
    let channels = cfg.channels as usize;
    let errors = health.clone();
    let failed = capture.clone();
    device
        .build_input_stream(
            cfg,
            move |input: &[T], _| {
                let Ok(mut take) = capture.try_lock() else {
                    return;
                };
                if take.len >= MAX_FRAMES {
                    return;
                }
                let mut peak = 0f32;
                for frame in input.chunks_exact(channels) {
                    let l = frame[0].to_sample::<f32>();
                    let r = frame[usize::from(channels > 1)].to_sample::<f32>();
                    peak = peak.max(l.abs()).max(r.abs());
                    take.push([l, r]);
                }
                health
                    .input_peak
                    .fetch_max(peak.to_bits(), Ordering::Relaxed);
                if take.len == MAX_FRAMES {
                    if let Ok(mut message) = health.error.lock() {
                        *message = Some(
                            "Recording limit reached. Stop recording to keep this take.".into(),
                        );
                    }
                }
            },
            move |e| {
                let message = format!("Microphone input stopped: {e}");
                if let Ok(mut take) = failed.lock() {
                    take.fault = Some(message.clone());
                }
                if let Ok(mut error) = errors.error.lock() {
                    *error = Some(message);
                }
            },
            None,
        )
        .map_err(|e| format!("Check microphone access: {e}"))
}

#[cfg(test)]
mod tests {
    use super::Capture;

    #[test]
    fn capture_keeps_stereo_and_order_across_blocks() {
        let mut take = Capture {
            rate: 44_100,
            ..Default::default()
        };
        assert!(take.take().is_err());
        for frame in 0..44100 {
            let sample = frame as f32 / 44100.;
            take.push([sample, -sample]);
        }
        let audio = take.take().unwrap();
        assert_eq!(audio.rate, 44100);
        assert_eq!(audio.frames.len(), 44100);
        for (frame, sample) in audio.frames.iter().enumerate() {
            let expected = frame as f32 / 44100.;
            assert_eq!(*sample, [expected, -expected]);
        }
        assert!(take.take().is_err());
    }
}
