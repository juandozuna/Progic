use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Project {
    pub name: String,
    pub bpm: f64,
    pub tracks: Vec<Track>,
    pub master: f32,
    pub cycle: bool,
    pub loop_start: f64,
    pub loop_end: f64,
    pub metronome: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Track {
    pub name: String,
    pub color: String,
    pub instrument: String,
    pub volume: f32,
    pub pan: f32,
    pub mute: bool,
    pub solo: bool,
    pub reverb: f32,
    pub delay: f32,
    pub clips: Vec<Clip>,
}
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Clip {
    pub name: String,
    pub start: f64,
    pub length: f64,
    pub offset: f64,
    pub asset: Option<String>,
    pub notes: Vec<Note>,
}
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Note {
    pub pitch: u8,
    pub start: f64,
    pub length: f64,
    pub velocity: f32,
}
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Asset {
    pub id: String,
    pub path: String,
    pub duration: f64,
    pub peaks: Vec<f32>,
}
