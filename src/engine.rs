//! Native audio playback, capture, synthesis and export.
mod device;
mod media;
mod mixer;
mod voice;

use self::{
    device::Devices,
    media::Audio,
    mixer::Mix,
    voice::{frequency, Voice},
};
use crate::model::{Asset, Project};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    path::Path,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex, MutexGuard,
    },
};

type Result<T> = std::result::Result<T, String>;
type Frame = [f32; 2];
type Library = HashMap<String, Arc<Audio>>;
const BOUNCE_RATE: u32 = 48_000;

struct Preview {
    voice: Voice,
    freq: f32,
    velocity: f32,
    elapsed: u32,
    rate: u32,
}

#[derive(Default)]
struct Player {
    mix: Option<Mix>,
    playing: bool,
    recording: bool,
    preview: Option<Preview>,
}

impl Player {
    fn next(&mut self) -> Frame {
        let mut out = [0.; 2];
        if self.playing {
            if let Some(mix) = &mut self.mix {
                if !self.recording && mix.done() {
                    self.playing = false;
                } else {
                    out = mix.next();
                }
            }
        }
        if let Some(p) = &mut self.preview {
            let t = p.elapsed as f32 / p.rate as f32;
            if t < 0.48 {
                let s = p.voice.value(p.freq, t, 0.48 - t) * p.velocity;
                for ch in &mut out {
                    *ch = (*ch + s).clamp(-1., 1.);
                }
                p.elapsed += 1;
            } else {
                self.preview = None;
            }
        }
        out
    }
}

pub struct Engine {
    devices: Devices,
    player: Arc<Mutex<Player>>,
    library: Mutex<Library>,
    // Retain takes across failed writes so callers can retry with another path.
    pending: Mutex<Option<Audio>>,
}

fn lock<T>(mutex: &Mutex<T>) -> Result<MutexGuard<'_, T>> {
    mutex
        .lock()
        .map_err(|_| "Audio engine state unavailable".into())
}

fn new_id() -> String {
    static INDEX: AtomicU64 = AtomicU64::new(1);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    format!("a{nanos:x}-{}", INDEX.fetch_add(1, Ordering::Relaxed))
}

impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}

impl Engine {
    pub fn new() -> Self {
        let player = Arc::new(Mutex::new(Player::default()));
        Self {
            devices: Devices::new(player.clone()),
            player,
            library: Mutex::default(),
            pending: Mutex::default(),
        }
    }

    fn register(&self, id: String, path: &Path, audio: Audio) -> Result<Asset> {
        let asset = Asset {
            id: id.clone(),
            path: path.to_string_lossy().into_owned(),
            duration: audio.frames.len() as f64 / audio.rate as f64,
            peaks: audio.peaks(),
        };
        lock(&self.library)?.insert(id, Arc::new(audio));
        Ok(asset)
    }

    pub fn load(&self, path: &Path) -> Result<Asset> {
        self.restore(&new_id(), path)
    }

    pub fn restore(&self, id: &str, path: &Path) -> Result<Asset> {
        self.register(id.to_string(), path, Audio::read(path)?)
    }

    fn compile(&self, project: &Project, rate: u32, offline: bool) -> Result<Mix> {
        let library = lock(&self.library)?;
        Mix::new(project, &library, rate, offline)
    }

    pub fn play(&self, project: Project, beat: f64) -> Result<()> {
        let rate = self.devices.output()?;
        let mut mix = self.compile(&project, rate, false)?;
        mix.seek(beat);
        let mut player = lock(&self.player)?;
        let old = player.mix.replace(mix);
        player.playing = true;
        drop(player);
        drop(old);
        Ok(())
    }

    pub fn update(&self, project: Project) -> Result<()> {
        let Some(rate) = lock(&self.player)?.mix.as_ref().map(|mix| mix.rate) else {
            return Ok(());
        };
        let mut mix = self.compile(&project, rate, false)?;
        let mut player = lock(&self.player)?;
        if let Some(prev) = &mut player.mix {
            mix.inherit(prev);
        }
        let old = player.mix.replace(mix);
        drop(player);
        drop(old);
        Ok(())
    }

    pub fn stop(&self) -> Result<()> {
        let mut player = lock(&self.player)?;
        player.playing = false;
        player.preview = None;
        Ok(())
    }

    pub fn preview(&self, instrument: String, pitch: u8, velocity: f32) -> Result<()> {
        let rate = self.devices.output()?;
        lock(&self.player)?.preview = Some(Preview {
            voice: Voice::new(&instrument, pitch),
            freq: frequency(pitch),
            velocity: velocity.clamp(0., 1.),
            elapsed: 0,
            rate,
        });
        Ok(())
    }

    pub fn status(&self) -> Result<Value> {
        let mut player = lock(&self.player)?;
        let (beat, levels, master) = if let Some(mix) = &mut player.mix {
            let data = (mix.beat(), mix.levels.clone(), mix.master);
            mix.levels.fill(0.);
            mix.master = [0.; 2];
            data
        } else {
            (0., Vec::new(), [0.; 2])
        };
        let playing = player.playing;
        let recording = player.recording;
        drop(player);
        Ok(
            json!({"beat":beat,"playing":playing,"recording":recording,"levels":levels,"master":master,
            "pending":lock(&self.pending)?.is_some(),"input":self.devices.peak(),"error":self.devices.error()}),
        )
    }

    pub fn record(&self) -> Result<()> {
        let pending = lock(&self.pending)?;
        if pending.is_some() {
            return Err("Finish saving the previous take first".into());
        }
        // Open output before input so startup does not add a large leading gap.
        self.devices.output()?;
        self.devices.record()?;
        lock(&self.player)?.recording = true;
        Ok(())
    }

    pub fn finish(&self, path: &Path) -> Result<Asset> {
        let mut pending = lock(&self.pending)?;
        if pending.is_none() {
            let audio = self.devices.finish();
            lock(&self.player)?.recording = false;
            *pending = Some(audio?);
        }
        let take = pending.as_ref().ok_or("No take in progress")?;
        media::write(path, take.rate, take.frames.iter().copied())?;
        self.register(new_id(), path, pending.take().ok_or("No take in progress")?)
    }

    pub fn bounce(&self, project: Project, path: &Path) -> Result<()> {
        let mut mix = self.compile(&project, BOUNCE_RATE, true)?;
        if mix.end == 0 {
            return Err("Add a region before bouncing".into());
        }
        if mix.end > (u32::MAX as u64 - 128) / 6 {
            return Err("Bounce exceeds the 4 GiB WAV limit".into());
        }
        media::write(path, BOUNCE_RATE, (0..mix.end).map(|_| mix.next()))
    }

    pub fn clear(&self) -> Result<()> {
        let mut pending = lock(&self.pending)?;
        if pending.is_some() || lock(&self.player)?.recording {
            return Err("Finish recording before closing the project".into());
        }
        self.devices.close()?;
        *lock(&self.player)? = Player::default();
        *pending = None;
        lock(&self.library)?.clear();
        Ok(())
    }
}

#[cfg(test)]
mod tests;
