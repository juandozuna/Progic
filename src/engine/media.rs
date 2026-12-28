//! Common file I/O. Keep media in its native sample rate and resample when
//! reading. Writes are staged beside the destination so errors leave it intact.
use super::{Frame, Result};
use std::{fs::File, io::BufWriter, path::Path};
use symphonia::core::{
    audio::SampleBuffer, errors::Error, formats::FormatOptions, io::MediaSourceStream, probe::Hint,
};

pub(super) struct Audio {
    pub rate: u32,
    pub frames: Vec<Frame>,
}

impl Audio {
    pub fn read(path: &Path) -> Result<Self> {
        let file = File::open(path).map_err(|e| e.to_string())?;
        let input = MediaSourceStream::new(Box::new(file), Default::default());
        let mut hint = Hint::new();
        if let Some(ext) = path.extension().and_then(|s| s.to_str()) {
            hint.with_extension(ext);
        }
        let opts = FormatOptions {
            enable_gapless: true,
            ..Default::default()
        };
        let mut reader = symphonia::default::get_probe()
            .format(&hint, input, &opts, &Default::default())
            .map_err(|e| format!("Unsupported audio file: {e}"))?
            .format;
        let track = reader.default_track().ok_or("No audio track in file")?;
        let id = track.id;
        let mut decoder = symphonia::default::get_codecs()
            .make(&track.codec_params, &Default::default())
            .map_err(|e| e.to_string())?;
        let mut result = Self {
            rate: 0,
            frames: Vec::new(),
        };
        loop {
            let packet = match reader.next_packet() {
                Ok(packet) => packet,
                Err(Error::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
                Err(e) => return Err(format!("Reading audio failed: {e}")),
            };
            if packet.track_id() != id {
                continue;
            }
            let decoded = decoder
                .decode(&packet)
                .map_err(|e| format!("Decoding audio failed: {e}"))?;
            let spec = *decoded.spec();
            if spec.rate == 0 || (result.rate != 0 && result.rate != spec.rate) {
                return Err("Invalid or changing sample rate".into());
            }
            result.rate = spec.rate;
            let channels = spec.channels.count();
            if !(1..=2).contains(&channels) {
                return Err("Please import mono or stereo audio".into());
            }
            if result.frames.len().saturating_add(decoded.frames()) > MAX_FRAMES {
                return Err("Audio exceeds the 512 MiB decoded clip limit".into());
            }
            let mut buf = SampleBuffer::<f32>::new(decoded.frames() as u64, spec);
            buf.copy_interleaved_ref(decoded);
            for ch in buf.samples().chunks_exact(channels) {
                if !ch.iter().all(|s| s.is_finite()) {
                    return Err("Audio contains invalid sample values".into());
                }
                // Allow floating-point files to carry over-range signals while
                // keeping extreme values from overflowing the signal chain.
                result
                    .frames
                    .push([ch[0], ch[channels - 1]].map(|v| v.clamp(-64., 64.)));
            }
        }
        if result.frames.is_empty() {
            return Err("Audio file is empty".into());
        }
        Ok(result)
    }

    pub fn peaks(&self) -> Vec<f32> {
        self.frames
            .chunks(self.frames.len().div_ceil(2048).max(1))
            .map(|chunk| {
                chunk
                    .iter()
                    .flatten()
                    .fold(0f32, |m, v| m.max(v.abs()))
                    .min(1.)
            })
            .collect()
    }

    pub fn at(&self, seconds: f64) -> Frame {
        let pos = seconds * self.rate as f64;
        let index = pos as usize;
        let Some(a) = self.frames.get(index) else {
            return [0.; 2];
        };
        let b = self.frames.get(index + 1).unwrap_or(a);
        let part = pos.fract() as f32;
        [a[0] + (b[0] - a[0]) * part, a[1] + (b[1] - a[1]) * part]
    }
}

pub(super) const MAX_FRAMES: usize = 512 * 1024 * 1024 / std::mem::size_of::<Frame>();

pub(super) fn write(path: &Path, rate: u32, frames: impl Iterator<Item = Frame>) -> Result<()> {
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: rate,
        bits_per_sample: 24,
        sample_format: hound::SampleFormat::Int,
    };
    let mut temp = tempfile::NamedTempFile::new_in(path.parent().unwrap_or(Path::new(".")))
        .map_err(|e| e.to_string())?;
    let mut writer = hound::WavWriter::new(BufWriter::new(temp.as_file_mut()), spec)
        .map_err(|e| e.to_string())?;
    for frame in frames {
        for value in frame {
            let pcm = (value.clamp(-1., 1.) * 8_388_607.).round() as i32;
            writer.write_sample(pcm).map_err(|e| e.to_string())?;
        }
    }
    writer.finalize().map_err(|e| e.to_string())?;
    temp.persist(path).map_err(|e| e.error.to_string())?;
    Ok(())
}
