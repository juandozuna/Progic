use super::*;
use crate::model::{Clip, Note, Track};

fn fixture() -> Project {
    Project {
        bpm: 120.,
        master: 1.,
        tracks: vec![Track {
            volume: 1.,
            instrument: "keys".into(),
            clips: vec![Clip {
                length: 1.,
                notes: vec![Note {
                    pitch: 69,
                    length: 0.5,
                    velocity: 0.8,
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }],
        ..Default::default()
    }
}

#[test]
fn native_engine_is_shareable_and_initializes_without_devices() {
    fn check<T: Send + Sync>() {}
    check::<Engine>();
    let engine = Engine::new();
    let status = engine.status().unwrap();
    assert_eq!(status["playing"], false);
    assert_eq!(status["recording"], false);
    assert_eq!(status["master"], json!([0., 0.]));
    engine.clear().unwrap();
}

#[test]
fn stereo_bounce_ignores_click_and_cycle_and_can_be_reimported() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("out.wav");
    let engine = Engine::new();
    let mut project = fixture();
    project.metronome = true;
    project.cycle = true;
    project.loop_end = 0.25;
    project.tracks[0].pan = -1.;
    project.tracks[0].clips[0].start = 1.;
    engine.bounce(project, &path).unwrap();
    let file = hound::WavReader::open(&path).unwrap();
    assert_eq!(file.spec().channels, 2);
    assert_eq!(file.spec().sample_rate, 48000);
    assert_eq!(file.spec().bits_per_sample, 24);
    assert_eq!(file.duration(), 48000);
    let audio = Audio::read(&path).unwrap();
    assert!(audio.frames[..24_000].iter().all(|s| s == &[0., 0.]));
    assert!(audio.frames.iter().any(|s| s[0].abs() > 0.05));
    assert!(audio.frames.iter().all(|s| s[1] == 0.));
    let asset = engine.load(&path).unwrap();
    assert_eq!(asset.duration, 1.);
    assert!(asset.peaks.len() <= 2048 && asset.peaks.iter().any(|&v| v > 0.05));
    engine.clear().unwrap();
    let restored = engine.restore(&asset.id, &path).unwrap();
    assert_eq!(asset.peaks, restored.peaks);
    assert_eq!(asset.id, restored.id);
}

#[test]
fn overlapping_audio_resamples_and_honors_offset_mute_solo_and_master() {
    let mut project = fixture();
    let mut clip = Clip {
        asset: Some("take".into()),
        offset: 1. / 24000.,
        length: 1.,
        ..Default::default()
    };
    project.tracks[0].clips = vec![clip.clone()];
    clip.start = 2. / 24000.;
    project.tracks[0].clips.push(clip);
    project.tracks[0].instrument = "audio".into();
    project.tracks[0].volume = 0.5;
    project.master = 0.5;
    project.tracks.push(project.tracks[0].clone());
    project.tracks[1].solo = true;
    let mut library = Library::new();
    library.insert(
        "take".into(),
        Arc::new(Audio {
            rate: 24000,
            frames: vec![[0.; 2], [1., 0.], [0., 1.]],
        }),
    );
    let mut mix = Mix::new(&project, &library, 48000, true).unwrap();
    assert_eq!(mix.next(), [0.25, 0.]);
    assert_eq!(mix.next(), [0.125, 0.125]);
    assert_eq!(mix.next(), [0.25, 0.25]);
    assert_eq!(mix.levels, vec![0., 0.5]);
    project.tracks[1].mute = true;
    assert_eq!(
        Mix::new(&project, &library, 48000, true).unwrap().next(),
        [0.; 2]
    );
}

#[test]
fn cycle_seeks_exactly_and_tempo_edits_preserve_beat() {
    let mut project = fixture();
    project.cycle = true;
    project.loop_start = 0.125;
    project.loop_end = 0.25;
    let mut mix = Mix::new(&project, &Library::new(), 48000, false).unwrap();
    mix.seek(0.125);
    let start = mix.next();
    assert_ne!(start, [0.; 2]);
    mix.seek(0.25);
    assert_eq!(mix.next(), start);
    project.bpm = 60.;
    let mut changed = Mix::new(&project, &Library::new(), 48000, false).unwrap();
    changed.inherit(&mut mix);
    assert_eq!(mix.beat(), changed.beat());
    assert_eq!(mix.position * 2, changed.position);
}

#[test]
fn reverb_and_delay_produce_a_tail_and_click_only_plays_live() {
    let mut project = fixture();
    project.metronome = true;
    project.tracks[0].mute = true;
    let mut click = Mix::new(&project, &Library::new(), 48000, false).unwrap();
    assert!((0..20).any(|_| click.next()[0].abs() > 0.01));
    project.tracks[0].mute = false;
    for delay in [true, false] {
        project.tracks[0].reverb = if delay { 0. } else { 1. };
        project.tracks[0].delay = if delay { 1. } else { 0. };
        let mut mix = Mix::new(&project, &Library::new(), 48000, true).unwrap();
        assert_eq!(mix.end, 120000);
        for _ in 0..24000 {
            mix.next();
        }
        assert!((0..10000).any(|_| mix.next()[0].abs() > 0.0001));
    }
}

#[test]
fn missing_media_invalid_tempo_and_empty_projects_do_not_overwrite_destination() {
    let file = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(file.path(), b"old").unwrap();
    let engine = Engine::new();
    let mut project = fixture();
    project.tracks[0].clips[0].asset = Some("unknown".into());
    assert!(engine.bounce(project, file.path()).is_err());
    let mut invalid = fixture();
    invalid.bpm = 0.;
    assert!(engine.bounce(invalid, file.path()).is_err());
    let mut empty = fixture();
    empty.tracks.clear();
    assert!(engine.bounce(empty, file.path()).is_err());
    assert_eq!(std::fs::read(file.path()).unwrap(), b"old");
}

#[test]
fn interrupted_take_save_can_be_retried() {
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::new();
    *engine.pending.lock().unwrap() = Some(Audio {
        rate: 48000,
        frames: vec![[0.2, -0.1]; 480],
    });
    assert!(engine
        .finish(&dir.path().join("missing/recording.wav"))
        .is_err());
    assert!(engine.clear().is_err());
    let path = dir.path().join("recording.wav");
    let asset = engine.finish(&path).unwrap();
    assert_eq!(asset.duration, 0.01);
    assert_eq!(Audio::read(&path).unwrap().frames.len(), 480);
    engine.clear().unwrap();
}

#[test]
fn each_instrument_and_percussion_voice_responds() {
    for (instrument, pitch) in [
        ("keys", 69),
        ("bass", 45),
        ("lead", 69),
        ("pluck", 69),
        ("pad", 69),
        ("organ", 69),
        ("drums", 36),
        ("drums", 38),
        ("drums", 42),
        ("drums", 47),
    ] {
        let v = Voice::new(instrument, pitch);
        let mut peak = 0f32;
        for n in 0..12000 {
            let t = n as f32 / 48000.;
            let y = v.value(frequency(pitch), t, 0.25 - t);
            assert!(y.is_finite() && y.abs() <= 1.);
            peak = peak.max(y.abs());
        }
        assert!(peak > 0.05);
    }
}

/// Device integration check. Opt in on a machine with an available audio device.
/// The master stays silent while individual track meters are exercised.
#[test]
#[ignore = "requires an audio output device"]
fn native_playback_keeps_time_while_muted() {
    let mut project = fixture();
    project.master = 0.;
    project.cycle = true;
    project.loop_end = 1.;
    let engine = Engine::new();
    engine.play(project.clone(), 0.).unwrap();
    let mut advanced = false;
    for _ in 0..100 {
        std::thread::sleep(std::time::Duration::from_millis(20));
        let status = engine.status().unwrap();
        assert_eq!(status["playing"], true);
        assert_eq!(status["master"], json!([0., 0.]));
        if status["levels"][0].as_f64().unwrap() > 0. && status["beat"].as_f64().unwrap() > 0. {
            advanced = true;
            break;
        }
    }
    assert!(advanced, "output stream did not advance");
    project.tracks[0].mute = true;
    engine.update(project).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(50));
    assert_eq!(engine.status().unwrap()["levels"], json!([0.]));
    engine.stop().unwrap();
    assert_eq!(engine.status().unwrap()["playing"], false);
    engine.clear().unwrap();
}
