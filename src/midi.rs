use crate::model::{Clip, Note, Project, Track};
use midly::{
    num::{u15, u24, u28, u4, u7},
    Format, Header, MetaMessage, MidiMessage, Smf, Timing, TrackEvent, TrackEventKind as E,
};
use std::{
    collections::{BTreeMap, VecDeque},
    path::Path,
};

pub fn read(bytes: &[u8]) -> Result<Vec<Track>, String> {
    let smf = Smf::parse(bytes).map_err(|e| e.to_string())?;
    let Timing::Metrical(ppqn) = smf.header.timing else {
        return Err("SMPTE MIDI time is not supported".into());
    };
    if ppqn == 0 || smf.header.format == Format::Sequential {
        return Err("Expected MIDI type 0 or 1 with a beat grid".into());
    }
    let mut out = vec![];
    for tr in smf.tracks {
        let mut name = String::new();
        let mut tick = 0u64;
        let mut pending: BTreeMap<(u8, u8), VecDeque<(u64, u8)>> = BTreeMap::new();
        let mut parts: BTreeMap<u8, Vec<Note>> = BTreeMap::new();
        let beat = |t: u64| t as f64 / ppqn.as_int() as f64;
        for ev in tr {
            tick += ev.delta.as_int() as u64;
            match ev.kind {
                E::Meta(MetaMessage::TrackName(n)) => {
                    name = String::from_utf8_lossy(n).chars().take(100).collect()
                }
                E::Midi { channel, message } => {
                    let ch = channel.as_int();
                    match message {
                        MidiMessage::NoteOn { key, vel } if vel > 0 => pending
                            .entry((ch, key.as_int()))
                            .or_default()
                            .push_back((tick, vel.as_int())),
                        MidiMessage::NoteOff { key, .. } | MidiMessage::NoteOn { key, .. } => {
                            if let Some((start, v)) = pending
                                .get_mut(&(ch, key.as_int()))
                                .and_then(|q| q.pop_front())
                            {
                                parts.entry(ch).or_default().push(Note {
                                    pitch: key.as_int(),
                                    velocity: v as f32 / 127.,
                                    start: beat(start),
                                    length: beat((tick - start).max(1)),
                                });
                            }
                        }
                        _ => (),
                    }
                }
                _ => (),
            }
        }
        for (ch, notes) in parts {
            let drums = ch == 9;
            let label = if name.is_empty() {
                format!("MIDI {}", ch + 1)
            } else {
                name.clone()
            };
            let length =
                (notes.iter().map(|n| n.start + n.length).fold(0.0, f64::max) / 4.).ceil() * 4.;
            out.push(Track {
                name: label.clone(),
                instrument: if drums { "drums" } else { "keys" }.into(),
                color: if drums { "#ff9959" } else { "#56cb95" }.into(),
                volume: 0.7,
                clips: vec![Clip {
                    name: label,
                    length,
                    notes,
                    ..Default::default()
                }],
                ..Default::default()
            });
        }
    }
    if out.is_empty() {
        return Err("This file has no complete MIDI notes".into());
    }
    Ok(out)
}

pub fn write(p: &Project, path: &Path) -> Result<(), String> {
    let mut smf = Smf::new(Header::new(
        Format::Parallel,
        Timing::Metrical(u15::new(480)),
    ));
    let event = |delta: u32, kind| TrackEvent {
        delta: u28::new(delta),
        kind,
    };
    let end = event(0, E::Meta(MetaMessage::EndOfTrack));
    smf.tracks.push(vec![
        event(
            0,
            E::Meta(MetaMessage::Tempo(u24::new((60e6 / p.bpm).round() as u32))),
        ),
        end,
    ]);
    for (i, t) in p
        .tracks
        .iter()
        .filter(|t| t.instrument != "audio")
        .enumerate()
    {
        let ch = if t.instrument == "drums" {
            9
        } else {
            let v = i % 15;
            v + usize::from(v >= 9)
        };
        let mut notes = Vec::new();
        for c in &t.clips {
            for n in &c.notes {
                if n.start >= c.length {
                    continue;
                }
                let at = ((c.start + n.start) * 480.).round() as u32;
                let until = ((c.start + (n.start + n.length).min(c.length)) * 480.).round() as u32;
                notes.push((at, true, n.pitch, (n.velocity * 127.).round().max(1.) as u8));
                notes.push((until.max(at + 1), false, n.pitch, 0));
            }
        }
        if notes.is_empty() {
            continue;
        }
        notes.sort_unstable();
        let mut events = vec![event(0, E::Meta(MetaMessage::TrackName(t.name.as_bytes())))];
        let mut prev = 0;
        for (at, on, key, v) in notes {
            let key = u7::new(key);
            let vel = u7::new(v);
            let message = if on {
                MidiMessage::NoteOn { key, vel }
            } else {
                MidiMessage::NoteOff { key, vel }
            };
            events.push(event(
                at - prev,
                E::Midi {
                    channel: u4::new(ch as u8),
                    message,
                },
            ));
            prev = at;
        }
        events.push(end);
        smf.tracks.push(events);
    }
    if smf.tracks.len() == 1 {
        return Err("No MIDI notes to export".into());
    }
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().ok_or("Invalid path")?)
        .map_err(|e| e.to_string())?;
    smf.write_std(&mut tmp).map_err(|e| e.to_string())?;
    tmp.persist(path).map_err(|e| e.to_string())?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("roundtrip.mid");
        let clip = Clip {
            start: 2.,
            length: 2.,
            notes: vec![Note {
                start: 1.,
                pitch: 38,
                length: 2.,
                velocity: 1.,
            }],
            ..Default::default()
        };
        let track = Track {
            instrument: "drums".into(),
            clips: vec![clip],
            ..Default::default()
        };
        write(
            &Project {
                tracks: vec![track],
                bpm: 128.,
                ..Default::default()
            },
            &path,
        )
        .unwrap();
        let data = read(&std::fs::read(path).unwrap()).unwrap();
        assert_eq!(data[0].instrument, "drums");
        let n = &data[0].clips[0].notes[0];
        assert_eq!((n.pitch, n.start, n.length), (38, 3., 1.));
    }
}
