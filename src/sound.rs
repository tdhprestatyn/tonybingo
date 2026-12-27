use crate::config::SoundCfg;
use macroquad::audio::{load_sound_from_bytes, play_sound, PlaySoundParams, Sound};
use std::collections::HashMap;
use std::f32::consts::TAU;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Sfx {
    Coin,
    Start,
    Drop,
    Tray,
    Accept,
    Daub,
    Reject,
    Penalty,
    Star,
    BonusTime,
    Line,
    Jackpot,
    Tick,
    GameOver,
    Win,
}

impl Sfx {
    const ALL: [Sfx; 15] = [
        Sfx::Coin, Sfx::Start, Sfx::Drop, Sfx::Tray, Sfx::Accept, Sfx::Daub, Sfx::Reject, Sfx::Penalty,
        Sfx::Star, Sfx::BonusTime, Sfx::Line, Sfx::Jackpot, Sfx::Tick, Sfx::GameOver, Sfx::Win,
    ];

    /// Key used in the `[sound.files]` config table.
    fn name(self) -> &'static str {
        match self {
            Sfx::Coin => "coin",
            Sfx::Start => "start",
            Sfx::Drop => "drop",
            Sfx::Tray => "tray",
            Sfx::Accept => "accept",
            Sfx::Daub => "daub",
            Sfx::Reject => "reject",
            Sfx::Penalty => "penalty",
            Sfx::Star => "star",
            Sfx::BonusTime => "bonus_time",
            Sfx::Line => "line",
            Sfx::Jackpot => "jackpot",
            Sfx::Tick => "tick",
            Sfx::GameOver => "game_over",
            Sfx::Win => "win",
        }
    }
}

pub struct Sounds {
    volume: f32,
    sounds: HashMap<Sfx, Sound>,
}

impl Sounds {
    pub async fn load(cfg: &SoundCfg) -> Self {
        let mut sounds = HashMap::new();
        if cfg.enabled {
            for sfx in Sfx::ALL {
                let bytes = match cfg.files.get(sfx.name()).filter(|p| !p.is_empty()) {
                    Some(path) => match std::fs::read(path) {
                        Ok(b) => b,
                        Err(e) => {
                            eprintln!("Sound file {path} for '{}' unreadable ({e}); using built-in", sfx.name());
                            wav(&synth(sfx))
                        }
                    },
                    None => wav(&synth(sfx)),
                };
                match load_sound_from_bytes(&bytes).await {
                    Ok(s) => {
                        sounds.insert(sfx, s);
                    }
                    Err(e) => eprintln!("Could not load sound '{}': {e:?}", sfx.name()),
                }
            }
        }
        Sounds { volume: cfg.volume, sounds }
    }

    pub fn play(&self, sfx: Sfx) {
        if let Some(s) = self.sounds.get(&sfx) {
            play_sound(s, PlaySoundParams { looped: false, volume: self.volume });
        }
    }
}

const RATE: f32 = 44100.0;

#[derive(Clone, Copy)]
enum Wave {
    Sine,
    Triangle,
    Square,
    Saw,
}

/// One synthesised note: start time, start/end frequency, duration, waveform, volume.
struct Note(f32, f32, f32, f32, Wave, f32);

fn render(notes: &[Note], noise: &[(f32, f32, f32)]) -> Vec<f32> {
    let end = notes
        .iter()
        .map(|n| n.0 + n.3)
        .chain(noise.iter().map(|n| n.0 + n.1))
        .fold(0.0, f32::max);
    let mut out = vec![0.0f32; (end * RATE) as usize + 1];
    for &Note(t0, f0, f1, dur, wave, vol) in notes {
        let start = (t0 * RATE) as usize;
        let len = (dur * RATE) as usize;
        let mut phase = 0.0f32;
        for i in 0..len {
            let t = i as f32 / len as f32;
            let freq = f0 + (f1 - f0) * t;
            phase = (phase + freq / RATE).fract();
            let v = match wave {
                Wave::Sine => (phase * TAU).sin(),
                Wave::Triangle => 1.0 - 4.0 * (phase - 0.5).abs(),
                Wave::Square => if phase < 0.5 { 0.6 } else { -0.6 },
                Wave::Saw => (2.0 * phase - 1.0) * 0.6,
            };
            let attack = (i as f32 / (0.004 * RATE)).min(1.0);
            let env = attack * (1.0 - t).powf(1.5);
            out[start + i] += v * env * vol;
        }
    }
    // Noise bursts: (start, duration, volume) with a fast exponential decay.
    let mut seed = 0x1234_5678u32;
    for &(t0, dur, vol) in noise {
        let start = (t0 * RATE) as usize;
        let len = (dur * RATE) as usize;
        for i in 0..len {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            let n = seed as f32 / u32::MAX as f32 * 2.0 - 1.0;
            out[start + i] += n * vol * (-(i as f32) / len as f32 * 5.0).exp();
        }
    }
    out
}

fn arpeggio(freqs: &[f32], step: f32, len: f32, wave: Wave, vol: f32) -> Vec<Note> {
    freqs
        .iter()
        .enumerate()
        .map(|(i, &f)| Note(i as f32 * step, f, f, len, wave, vol))
        .collect()
}

fn synth(sfx: Sfx) -> Vec<f32> {
    use Wave::*;
    match sfx {
        Sfx::Coin => render(&[Note(0.0, 988.0, 988.0, 0.08, Square, 0.35), Note(0.07, 1319.0, 1319.0, 0.35, Square, 0.35)], &[]),
        Sfx::Start => render(&arpeggio(&[523.0, 659.0, 784.0, 1047.0], 0.07, 0.18, Square, 0.3), &[]),
        Sfx::Drop => render(
            &[Note(0.0, 190.0, 80.0, 0.14, Sine, 0.9), Note(0.09, 160.0, 90.0, 0.08, Sine, 0.4)],
            &[(0.0, 0.02, 0.5), (0.09, 0.015, 0.25)],
        ),
        Sfx::Tray => render(&[Note(0.0, 420.0, 300.0, 0.06, Sine, 0.5)], &[(0.0, 0.012, 0.35)]),
        Sfx::Accept => render(&[Note(0.0, 880.0, 880.0, 0.09, Triangle, 0.5), Note(0.07, 1320.0, 1320.0, 0.14, Triangle, 0.5)], &[]),
        Sfx::Daub => render(
            &[Note(0.0, 1047.0, 1047.0, 0.35, Sine, 0.45), Note(0.0, 2094.0, 2094.0, 0.2, Sine, 0.15), Note(0.0, 3141.0, 3141.0, 0.1, Sine, 0.08)],
            &[],
        ),
        Sfx::Reject => render(&[Note(0.0, 330.0, 160.0, 0.18, Square, 0.25)], &[]),
        Sfx::Penalty => render(&[Note(0.0, 110.0, 104.0, 0.4, Saw, 0.5), Note(0.0, 116.0, 110.0, 0.4, Saw, 0.4)], &[]),
        Sfx::Star => render(&arpeggio(&[1047.0, 1319.0, 1568.0, 2093.0, 2637.0], 0.045, 0.2, Triangle, 0.4), &[]),
        Sfx::BonusTime => {
            let mut n = vec![Note(0.0, 400.0, 1200.0, 0.22, Sine, 0.5)];
            n.push(Note(0.2, 1568.0, 1568.0, 0.25, Triangle, 0.4));
            render(&n, &[])
        }
        Sfx::Line => {
            let mut n = arpeggio(&[523.0, 659.0, 784.0], 0.1, 0.15, Square, 0.3);
            n.push(Note(0.3, 1047.0, 1047.0, 0.5, Square, 0.3));
            render(&n, &[])
        }
        Sfx::Jackpot => {
            let mut n = arpeggio(&[523.0, 659.0, 784.0, 1047.0, 784.0, 1047.0, 1319.0], 0.09, 0.14, Square, 0.3);
            n.push(Note(0.63, 1568.0, 1568.0, 0.7, Square, 0.3));
            render(&n, &[])
        }
        Sfx::Tick => render(&[Note(0.0, 1200.0, 1200.0, 0.03, Square, 0.25)], &[]),
        Sfx::GameOver => render(&arpeggio(&[784.0, 659.0, 523.0, 392.0], 0.16, 0.3, Triangle, 0.45), &[]),
        Sfx::Win => {
            let mut n = arpeggio(&[523.0, 659.0, 784.0, 1047.0, 1319.0, 1568.0], 0.08, 0.2, Square, 0.28);
            n.extend(arpeggio(&[1047.0, 1319.0, 1568.0, 2093.0], 0.0, 0.8, Triangle, 0.2).into_iter().map(|Note(_, a, b, d, w, v)| Note(0.5, a, b, d, w, v)));
            render(&n, &[])
        }
    }
}

/// 16-bit stereo PCM WAV.
fn wav(samples: &[f32]) -> Vec<u8> {
    let data_len = (samples.len() * 4) as u32;
    let mut b = Vec::with_capacity(44 + data_len as usize);
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + data_len).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&2u16.to_le_bytes());
    b.extend_from_slice(&(RATE as u32).to_le_bytes());
    b.extend_from_slice(&(RATE as u32 * 4).to_le_bytes());
    b.extend_from_slice(&4u16.to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&data_len.to_le_bytes());
    for &s in samples {
        let v = ((s.clamp(-1.0, 1.0)) * 32767.0) as i16;
        b.extend_from_slice(&v.to_le_bytes());
        b.extend_from_slice(&v.to_le_bytes());
    }
    b
}
