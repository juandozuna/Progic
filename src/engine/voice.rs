//! Seekable oscillators. Evaluating from elapsed time lets previews, jumps,
//! cycle playback and offline bounces use exactly the same instruments.
use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug)]
pub(super) enum Voice {
    Keys,
    Bass,
    Pad,
    Lead,
    Pluck,
    Organ,
    Kit(u8),
}

impl Voice {
    pub fn new(instrument: &str, pitch: u8) -> Self {
        match instrument {
            "bass" => Self::Bass,
            "pad" => Self::Pad,
            "lead" => Self::Lead,
            "pluck" => Self::Pluck,
            "organ" => Self::Organ,
            "drums" => Self::Kit(pitch),
            _ => Self::Keys,
        }
    }

    // A simple integer hash keeps percussion repeatable when seeking.
    fn noise(sample: u32) -> f32 {
        let mut v = sample.wrapping_mul(0x9e3779b9);
        v ^= v >> 15;
        v = v.wrapping_mul(0x85ebca6b);
        v ^= v >> 16;
        v as f32 / (u32::MAX as f32 * 0.5) - 1.0
    }

    fn drum(pitch: u8, t: f32) -> f32 {
        let n = (t * 44_100.) as u32;
        let noise = Self::noise(n);
        let bright = (noise - Self::noise(n.wrapping_sub(1))) * 0.6;
        match pitch {
            35 | 36 => {
                // Pitch envelope falls quickly to 49 Hz.
                let phase = TAU * (49. * t + 2.3 * (1. - (-57. * t).exp()));
                0.86 * phase.sin() * (-8.0 * t).exp() + 0.1 * noise * (-90. * t).exp()
            }
            37..=40 => {
                let snap = if pitch == 39 {
                    0.4 + 0.6 * (t * 160.).sin().abs()
                } else {
                    1.
                };
                (0.58 * noise * snap + 0.34 * (t * TAU * 187.).sin()) * (-15. * t).exp()
            }
            42 | 44 | 46 | 49 | 51 | 52 | 53 | 55 | 57 | 59 => {
                let decay = match pitch {
                    42 | 44 => 48.,
                    46 => 10.,
                    _ => 4.,
                };
                0.34 * bright * (-decay * t).exp()
            }
            _ => {
                let f = 100. * 2f32.powf((pitch as f32 - 41.) / 12.);
                ((TAU * (f * t + 0.6 * (1. - (-30. * t).exp()))).sin() * 0.58 + noise * 0.12)
                    * (-11. * t).exp()
            }
        }
    }

    pub fn value(self, freq: f32, t: f32, left: f32) -> f32 {
        if let Self::Kit(pitch) = self {
            return Self::drum(pitch, t) * (left * 180.).min(1.);
        }
        let p = TAU * freq * t;
        let attack = match self {
            Self::Pad => 0.11,
            Self::Pluck => 0.002,
            _ => 0.006,
        };
        let wave = match self {
            Self::Keys => {
                let fm = (p * 2.003).sin() * (-5. * t).exp();
                (0.32 * (p + fm).sin() + 0.055 * (p * 3.01).sin()) * (-1.6 * t).exp()
            }
            Self::Bass => 0.38 * p.sin() + 0.09 * (p * 2.).sin() + 0.05 * (p * 3.).sin(),
            Self::Pad => {
                0.11 * ((p * 0.995).sin() + p.sin() + (p * 1.006).sin()) + 0.045 * (p * 2.).sin()
            }
            Self::Lead => 0.31 * (p + 0.06 * (TAU * 5.5 * t).sin() + 0.75 * (p * 2.).sin()).sin(),
            Self::Pluck => {
                0.28 * (p.sin() + 0.55 * (2. * p).sin() + 0.29 * (p * 3.).sin()) * (-6. * t).exp()
            }
            Self::Organ => {
                0.19 * p.sin()
                    + 0.11 * (2. * p).sin()
                    + 0.065 * (3. * p).sin()
                    + 0.04 * (4. * p).sin()
            }
            Self::Kit(_) => unreachable!(),
        };
        wave * (t / attack).min(1.) * (left / 0.028).min(1.)
    }
}

pub(super) fn frequency(pitch: u8) -> f32 {
    440. * 2f32.powf((pitch as f32 - 69.) / 12.)
}

pub(super) fn click(beat: f64, seconds_per_beat: f64) -> f32 {
    let t = (beat.fract() * seconds_per_beat) as f32;
    if t > 0.04 {
        return 0.;
    }
    let freq = if (beat as u64).is_multiple_of(4) {
        1580.
    } else {
        1050.
    };
    0.24 * (t * TAU * freq).sin() * (-150. * t).exp()
}
