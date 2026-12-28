//! A project is a versioned JSON score and the original recordings it uses.
//! Never use paths from an archive or the webview as host filesystem paths.
use crate::{
    engine::Engine,
    model::{Asset, Project},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::File,
    io::{self, Read, Write},
    path::{Path, PathBuf},
};
use tempfile::{NamedTempFile, TempDir};
use zip::{write::SimpleFileOptions, ZipArchive, ZipWriter};

type Result<T> = std::result::Result<T, String>;
fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

#[derive(Serialize, Deserialize)]
struct Manifest {
    version: u8,
    project: Project,
}
pub struct Session {
    pub engine: Engine,
    pub dir: TempDir,
    pub assets: BTreeMap<String, Asset>,
    pub file: Option<PathBuf>,
}

pub fn validate(p: &Project) -> Result<()> {
    if !(20.0..=400.0).contains(&p.bpm)
        || !(0.0..=2.0).contains(&p.master)
        || p.loop_start < 0.
        || p.loop_end <= p.loop_start
        || p.loop_end > 1e6
        || p.tracks.len() > 256
    {
        return Err("Invalid tempo, cycle range, track count or master volume".into());
    }
    for t in &p.tracks {
        if t.color.len() != 7
            || !t.color.starts_with('#')
            || !t.color[1..].bytes().all(|b| b.is_ascii_hexdigit())
            || !matches!(
                t.instrument.as_str(),
                "keys" | "bass" | "lead" | "organ" | "drums" | "pad" | "pluck" | "audio"
            )
            || !(0.0..=2.0).contains(&t.volume)
            || !(-1.0..=1.0).contains(&t.pan)
            || !(0.0..=1.0).contains(&t.reverb)
            || !(0.0..=1.0).contains(&t.delay)
        {
            return Err("Invalid track settings".into());
        }
        for c in &t.clips {
            if c.start < 0.
                || c.length <= 0.
                || c.offset < 0.
                || (c.start + c.length) * 60. / p.bpm > 14400.
                || c.notes.iter().any(|n| {
                    n.start < 0.
                        || n.pitch > 127
                        || n.length <= 0.
                        || !(0.0..=1.0).contains(&n.velocity)
                })
            {
                return Err("Invalid region or project exceeds four hours".into());
            }
        }
    }
    Ok(())
}

fn media(p: &Project) -> BTreeSet<&str> {
    p.tracks
        .iter()
        .flat_map(|t| &t.clips)
        .filter_map(|c| c.asset.as_deref())
        .collect()
}
impl Session {
    pub fn new() -> Result<Self> {
        Ok(Self {
            engine: Engine::new(),
            dir: tempfile::tempdir().map_err(err)?,
            assets: BTreeMap::new(),
            file: None,
        })
    }
    pub fn save(&mut self, p: Project, path: PathBuf) -> Result<()> {
        validate(&p)?;
        let mut temp =
            NamedTempFile::new_in(path.parent().ok_or("Invalid save path")?).map_err(err)?;
        let mut out = ZipWriter::new(&mut temp);
        let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        let data = Manifest {
            version: 1,
            project: p,
        };
        let json = serde_json::to_vec(&data).map_err(err)?;
        if json.len() > 32 * 1024 * 1024 {
            return Err("Score exceeds 32 MiB".into());
        }
        out.start_file("score.json", opts).map_err(err)?;
        out.write_all(&json).map_err(err)?;
        for (i, id) in media(&data.project).into_iter().enumerate() {
            let asset = self.assets.get(id).ok_or("Missing audio")?;
            let mut file = File::open(&asset.path).map_err(err)?;
            if file.metadata().map_err(err)?.len() > 1024 * 1024 * 1024 {
                return Err("Source exceeds 1 GiB".into());
            }
            out.start_file(format!("media/{i}"), opts).map_err(err)?;
            io::copy(&mut file, &mut out).map_err(err)?;
        }
        out.finish().map_err(err)?;
        temp.as_file().sync_all().map_err(err)?;
        temp.persist(&path).map_err(err)?;
        self.file = Some(path);
        Ok(())
    }
    pub fn open(path: &Path) -> Result<(Self, Project)> {
        let mut archive = ZipArchive::new(File::open(path).map_err(err)?).map_err(err)?;
        let mut buf = Vec::new();
        archive
            .by_name("score.json")
            .map_err(err)?
            .take(32 * 1024 * 1024 + 1)
            .read_to_end(&mut buf)
            .map_err(err)?;
        if buf.len() > 32 * 1024 * 1024 {
            return Err("Score too large".into());
        }
        let doc: Manifest = serde_json::from_slice(&buf).map_err(err)?;
        if doc.version != 1 {
            return Err("Unsupported Progic project version".into());
        }
        validate(&doc.project)?;
        let mut s = Session::new()?;
        for (i, id) in media(&doc.project).into_iter().enumerate() {
            let mut input = archive.by_name(&format!("media/{i}")).map_err(err)?;
            if input.size() > 1024 * 1024 * 1024
                || input.compression() != zip::CompressionMethod::Stored
            {
                return Err("Invalid embedded media".into());
            }
            let dest = s.dir.path().join(format!("source-{i}"));
            io::copy(&mut input, &mut File::create(&dest).map_err(err)?).map_err(err)?;
            let a = s.engine.restore(id, &dest)?;
            s.assets.insert(id.to_owned(), a);
        }
        s.file = Some(path.into());
        Ok((s, doc.project))
    }
}

pub fn self_test() -> Result<()> {
    use crate::model::{Clip, Note, Track};
    let mut s = Session::new()?;
    let dir = tempfile::tempdir().map_err(err)?;
    let clip = Clip {
        length: 1.,
        notes: vec![Note {
            pitch: 69,
            length: 0.5,
            velocity: 0.6,
            ..Default::default()
        }],
        ..Default::default()
    };
    let track = Track {
        color: "#4887ff".into(),
        instrument: "keys".into(),
        volume: 1.,
        clips: vec![clip],
        ..Default::default()
    };
    let mut p = Project {
        bpm: 120.,
        master: 1.,
        tracks: vec![track],
        loop_end: 4.,
        ..Default::default()
    };
    let wav = dir.path().join("note.wav");
    s.engine.bounce(p.clone(), &wav)?;
    let a = s.engine.load(&wav)?;
    if !a.peaks.iter().any(|x| *x > 0.001) {
        return Err("Silent render".into());
    }
    let t = &mut p.tracks[0];
    t.instrument = "audio".into();
    t.clips[0].notes.clear();
    t.clips[0].asset = Some(a.id.clone());
    s.assets.insert(a.id.clone(), a);
    let file = dir.path().join("test.progic");
    s.save(p, file.clone())?;
    std::fs::remove_file(&wav).map_err(err)?;
    let (opened, project) = Session::open(&file)?;
    opened.engine.bounce(project, &wav)?;
    if opened.engine.load(&wav)?.peaks.iter().all(|v| *v < 0.001) {
        return Err("Silent restored audio".into());
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    #[test]
    fn portable_session() {
        super::self_test().unwrap()
    }
    #[test]
    fn invalid_loop() {
        assert!(super::validate(&crate::model::Project {
            bpm: 100.,
            loop_start: 5.,
            loop_end: 4.,
            ..Default::default()
        })
        .is_err())
    }
}
