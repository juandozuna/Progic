use super::{
    media::Audio,
    voice::{self, Voice},
    Frame, Library, Result,
};
use crate::model::Project;
use std::sync::Arc;

enum Source {
    Sample(Arc<Audio>, f64),
    Note(Voice, f32, f32),
}

struct Event {
    start: u64,
    end: u64,
    latest_end: u64,
    source: Source,
}

struct Channel {
    events: Vec<Event>,
    gain: Frame,
    reverb: f32,
    delay: f32,
}

impl Channel {
    fn sample(&self, pos: u64, dt: f64) -> Frame {
        let mut mix = [0.; 2];
        // Skip the completed prefix even with overlapping MIDI notes.
        let first = self.events.partition_point(|event| event.latest_end <= pos);
        for event in &self.events[first..] {
            if event.start > pos {
                break;
            }
            if event.end <= pos {
                continue;
            }
            let elapsed = (pos - event.start) as f64 * dt;
            let s = match &event.source {
                Source::Sample(audio, offset) => audio.at(elapsed + offset),
                Source::Note(voice, freq, gain) => {
                    let left = (event.end - pos) as f64 * dt;
                    [voice.value(*freq, elapsed as f32, left as f32) * gain; 2]
                }
            };
            mix[0] += s[0];
            mix[1] += s[1];
        }
        [mix[0] * self.gain[0], mix[1] * self.gain[1]]
    }
}

struct Echo {
    buffer: Vec<Frame>,
    cursor: usize,
    feedback: f32,
}

impl Echo {
    fn new(size: usize, feedback: f32) -> Self {
        Self {
            buffer: vec![[0.; 2]; size.max(1)],
            cursor: 0,
            feedback,
        }
    }
    fn process(&mut self, input: Frame) -> Frame {
        let out = self.buffer[self.cursor];
        // Cross feedback widens the effect on panned sources.
        self.buffer[self.cursor] = [
            input[0] + out[1] * self.feedback,
            input[1] + out[0] * self.feedback,
        ]
        .map(|v| if v.abs() < 1e-15 { 0. } else { v }); // Avoid subnormal feedback during silence.
        self.cursor = (self.cursor + 1) % self.buffer.len();
        out
    }
}

struct Sends {
    room: [Echo; 6],
    delay: Echo,
}

impl Sends {
    fn new(rate: u32, frames_per_beat: f64) -> Self {
        Self {
            room: [0.0297, 0.0371, 0.0411, 0.0437, 0.0531, 0.0593]
                .map(|seconds| Echo::new((rate as f64 * seconds) as usize, 0.72)),
            delay: Echo::new((frames_per_beat * 0.75) as usize, 0.42),
        }
    }

    fn add(&mut self, mix: &mut Frame, reverb: Frame, delay: Frame) {
        let echo = self.delay.process(delay);
        mix[0] += 0.60 * echo[0];
        mix[1] += 0.60 * echo[1];
        for line in &mut self.room {
            let room = line.process(reverb);
            mix[0] += 0.135 * room[0];
            mix[1] += 0.135 * room[1];
        }
    }
}

/// Compile all beat-to-frame conversions, media lookups, solo logic and effect
/// buffers on the control thread, outside the audio callback.
pub(super) struct Mix {
    channels: Vec<Channel>,
    pub levels: Vec<f32>,
    pub master: Frame,
    pub rate: u32,
    pub position: u64,
    pub end: u64,
    pub frames_per_beat: f64,
    volume: f32,
    cycle: Option<(u64, u64)>,
    metronome: bool,
    sends: Option<Sends>,
}

impl Mix {
    pub fn new(project: &Project, library: &Library, rate: u32, offline: bool) -> Result<Self> {
        if !(1.0..=1000.).contains(&project.bpm) {
            return Err("Invalid tempo".into());
        }
        let frames_per_beat = (60. / project.bpm) * rate as f64;
        let frame = |beat: f64| (beat * frames_per_beat).round() as u64;
        let mut channels = Vec::new();
        let mut end = 0;
        let solo = project.tracks.iter().any(|track| track.solo);
        let mut has_fx = false;
        for track in &project.tracks {
            let audible = !(track.mute || (solo && !track.solo));
            let pan = track.pan.clamp(-1., 1.);
            let volume = track.volume.clamp(0., 4.);
            let mut channel = Channel {
                events: Vec::new(),
                gain: [
                    volume * (1. - pan.max(0.)).sqrt(),
                    volume * (1. + pan.min(0.)).sqrt(),
                ],
                reverb: track.reverb.clamp(0., 1.),
                delay: track.delay.clamp(0., 1.),
            };
            for clip in &track.clips {
                let start = frame(clip.start);
                let clip_end = frame(clip.start + clip.length);
                end = end.max(clip_end);
                if !audible || start >= clip_end {
                    continue;
                }
                if let Some(id) = &clip.asset {
                    let sample = library
                        .get(id)
                        .ok_or_else(|| format!("Missing media for {}", clip.name))?;
                    channel.events.push(Event {
                        start,
                        end: clip_end,
                        latest_end: 0,
                        source: Source::Sample(sample.clone(), clip.offset.max(0.)),
                    });
                } else {
                    for note in &clip.notes {
                        let at = clip.start + note.start.max(0.);
                        let note_end = frame(at + note.length).min(clip_end);
                        if frame(at) >= note_end {
                            continue;
                        }
                        let source = Source::Note(
                            Voice::new(&track.instrument, note.pitch),
                            voice::frequency(note.pitch),
                            note.velocity.clamp(0., 1.),
                        );
                        channel.events.push(Event {
                            start: frame(at),
                            end: note_end,
                            latest_end: 0,
                            source,
                        });
                    }
                }
            }
            channel.events.sort_unstable_by_key(|e| e.start);
            let mut latest_end = 0;
            for e in &mut channel.events {
                latest_end = latest_end.max(e.end);
                e.latest_end = latest_end;
            }
            has_fx |= !channel.events.is_empty() && (channel.reverb > 0. || channel.delay > 0.);
            channels.push(channel);
        }
        let cycle_start = frame(project.loop_start);
        let cycle_end = frame(project.loop_end);
        let cycle = (!offline && project.cycle && cycle_start < cycle_end)
            .then_some((cycle_start, cycle_end));
        let sends = has_fx.then(|| Sends::new(rate, frames_per_beat));
        if has_fx {
            end = end.saturating_add(2 * rate as u64);
        }
        Ok(Self {
            levels: vec![0.; channels.len()],
            master: [0.; 2],
            channels,
            rate,
            frames_per_beat,
            position: 0,
            end,
            volume: project.master.clamp(0., 4.),
            cycle,
            metronome: !offline && project.metronome,
            sends,
        })
    }

    pub fn inherit(&mut self, previous: &mut Self) {
        self.seek(previous.beat());
        if self.rate == previous.rate
            && self.frames_per_beat == previous.frames_per_beat
            && self.sends.is_some()
            && previous.sends.is_some()
        {
            std::mem::swap(&mut self.sends, &mut previous.sends);
        }
    }

    pub fn seek(&mut self, beat: f64) {
        self.position = (beat.max(0.) * self.frames_per_beat).round() as u64;
    }
    pub fn beat(&self) -> f64 {
        self.position as f64 / self.frames_per_beat
    }
    pub fn done(&self) -> bool {
        self.cycle.is_none() && self.position >= self.end
    }

    pub fn next(&mut self) -> Frame {
        if let Some((start, end)) = self.cycle {
            if self.position >= end {
                self.position = start;
            }
        }
        let mut out = [0.; 2];
        let mut room = [0.; 2];
        let mut echo = [0.; 2];
        let dt = 1. / self.rate as f64;
        for (channel, level) in self.channels.iter().zip(&mut self.levels) {
            let s = channel.sample(self.position, dt);
            *level = level.max(s[0].abs()).max(s[1].abs());
            for i in 0..2 {
                out[i] += s[i];
                room[i] += channel.reverb * s[i];
                echo[i] += channel.delay * s[i];
            }
        }
        if let Some(fx) = &mut self.sends {
            fx.add(&mut out, room, echo);
        }
        let click = if self.metronome {
            voice::click(self.beat(), self.frames_per_beat * dt)
        } else {
            0.
        };
        self.position = self.position.saturating_add(1);
        for (s, peak) in out.iter_mut().zip(&mut self.master) {
            *s = ((*s + click) * self.volume).clamp(-1., 1.);
            *peak = peak.max(s.abs());
        }
        out
    }
}
