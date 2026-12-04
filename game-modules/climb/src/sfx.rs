//! The climb's sounds, made from code (no samples): written to
//! `assets/*.wav` (16-bit mono, 22.05 kHz) by an ignored test,
//! `cargo test -p climb make_sounds -- --ignored`.
//!
//! The cue list (lib.rs plays them; all soft, none for a move not made):
//!
//! | Sound | When | How it sounds |
//! |---|---|---|
//! | `grip.wav`, `grip2`, `grip3` | a hand takes a hold (one of three, a little louder or softer) | a soft, dry pat with a little chalk grit |
//! | `step.wav`, `step2`, `step3` | a foot goes onto a foothold (as the grips) | a rubber-sole scuff on rock |
//! | `clip.wav` | the rope clips a quickdraw on the way up | a light double carabiner clink |
//! | `chalk.wav` | resting on a ledge (a chalk-up) | a puff of chalk dust |
//! | `ledge.wav` | the climber stands on a rest ledge | two warm rising bell notes |
//! | `whoosh.wav` | the dyno's leap | an airy rising swoosh |
//! | `summit.wav` | standing on the top | a bright rising arpeggio and a chord |
//! | `wind.wav` | outdoors, a gust every 5.5 s, overlapping (a sound, not music: the family's music keeps its channel) | a soft wind fading in and out |
//!
//! Positive only: nothing sounds for a reach not made or a step not taken.

#![cfg(test)]

use std::f32::consts::TAU;

pub const RATE: u32 = 22_050;

/// A small noise source (xorshift), -1..1.
struct Noise(u32);
impl Noise {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 as f32 / u32::MAX as f32) * 2.0 - 1.0
    }
}

/// One-pole low-pass over a signal (cutoff Hz).
fn lowpass(x: &[f32], hz: f32) -> Vec<f32> {
    let a = 1.0 - (-TAU * hz / RATE as f32).exp();
    let mut y = 0.0;
    x.iter()
        .map(|&v| {
            y += (v - y) * a;
            y
        })
        .collect()
}

fn highpass(x: &[f32], hz: f32) -> Vec<f32> {
    let lp = lowpass(x, hz);
    x.iter().zip(lp).map(|(a, b)| a - b).collect()
}

fn len(secs: f32) -> usize {
    (secs * RATE as f32) as usize
}

/// Attack then exponential decay.
fn env(i: usize, attack: f32, decay: f32) -> f32 {
    let t = i as f32 / RATE as f32;
    if t < attack {
        t / attack
    } else {
        (-(t - attack) / decay).exp()
    }
}

fn normalize(mut x: Vec<f32>, peak: f32) -> Vec<f32> {
    let m = x.iter().fold(0.0f32, |a, &v| a.max(v.abs())).max(1e-6);
    for v in &mut x {
        *v *= peak / m;
    }
    // (A few ms fade at both ends: no clicks.)
    let f = len(0.004).min(x.len() / 2);
    let n = x.len();
    for i in 0..f {
        let k = i as f32 / f as f32;
        x[i] *= k;
        x[n - 1 - i] *= k;
    }
    x
}

/// A hand on a hold: three takes (a little higher or lower, drier or
/// grittier) so ~20 a level don't repeat.
fn grip(v: u32) -> Vec<f32> {
    let mut nz = Noise(11 + v * 17);
    let n = len(0.16);
    let f = [140.0, 118.0, 162.0][v as usize % 3];
    let thud: Vec<f32> = (0..n)
        .map(|i| (TAU * f * i as f32 / RATE as f32).sin() * env(i, 0.002, 0.03))
        .collect();
    let grit = lowpass(
        &highpass(&(0..n).map(|_| nz.next()).collect::<Vec<_>>(), 1500.0),
        [5000.0, 4000.0, 6200.0][v as usize % 3],
    );
    normalize(
        (0..n)
            .map(|i| thud[i] * 0.8 + grit[i] * 0.35 * env(i, 0.001, 0.025))
            .collect(),
        0.6,
    )
}

/// A foot on a foothold: three takes, as the grips.
fn step(v: u32) -> Vec<f32> {
    let mut nz = Noise(23 + v * 29);
    let n = len(0.22);
    let raw: Vec<f32> = (0..n).map(|_| nz.next()).collect();
    let scuff = lowpass(
        &highpass(&raw, [400.0, 330.0, 500.0][v as usize % 3]),
        [2200.0, 1800.0, 2700.0][v as usize % 3],
    );
    let f = [90.0, 78.0, 104.0][v as usize % 3];
    let body: Vec<f32> = (0..n)
        .map(|i| (TAU * f * i as f32 / RATE as f32).sin() * env(i, 0.003, 0.04))
        .collect();
    normalize(
        (0..n)
            .map(|i| scuff[i] * env(i, 0.01, 0.06) + body[i] * 0.5)
            .collect(),
        0.5,
    )
}

fn clip() -> Vec<f32> {
    let n = len(0.5);
    let ring = |i: usize, t0: f32, f: f32| {
        let t = i as f32 / RATE as f32 - t0;
        if t < 0.0 {
            0.0
        } else {
            ((TAU * f * t).sin()
                + 0.5 * (TAU * f * 2.76 * t).sin()
                + 0.3 * (TAU * f * 5.4 * t).sin())
                * (-t / 0.08).exp()
        }
    };
    normalize(
        (0..n)
            .map(|i| ring(i, 0.0, 2350.0) + 0.8 * ring(i, 0.07, 2900.0))
            .collect(),
        0.35,
    )
}

fn chalk() -> Vec<f32> {
    let mut nz = Noise(37);
    let n = len(0.5);
    let raw: Vec<f32> = (0..n).map(|_| nz.next()).collect();
    let puff = lowpass(&highpass(&raw, 700.0), 3500.0);
    normalize((0..n).map(|i| puff[i] * env(i, 0.04, 0.12)).collect(), 0.4)
}

fn bell(f: f32, t: f32) -> f32 {
    if t < 0.0 {
        return 0.0;
    }
    let e = (t / 0.004).min(1.0) * (-t / 0.7).exp();
    ((TAU * f * t).sin() + 0.35 * (TAU * f * 2.0 * t).sin() + 0.15 * (TAU * f * 3.01 * t).sin()) * e
}

fn ledge() -> Vec<f32> {
    let n = len(1.4);
    // G5 then C6.
    normalize(
        (0..n)
            .map(|i| {
                let t = i as f32 / RATE as f32;
                bell(784.0, t) + bell(1046.5, t - 0.16)
            })
            .collect(),
        0.45,
    )
}

fn whoosh() -> Vec<f32> {
    let mut nz = Noise(41);
    let n = len(0.6);
    let raw: Vec<f32> = (0..n).map(|_| nz.next()).collect();
    // A band of noise sweeping up.
    let mut out = Vec::with_capacity(n);
    let (mut lo, mut y) = (0.0f32, 0.0f32);
    for (i, &v) in raw.iter().enumerate() {
        let u = i as f32 / n as f32;
        let hz = 300.0 + 2500.0 * u * u;
        let a = 1.0 - (-TAU * hz / RATE as f32).exp();
        y += (v - y) * a;
        lo += (y - lo) * (1.0 - (-TAU * hz * 0.5 / RATE as f32).exp());
        let e = (u * 4.0).min(1.0) * (1.0 - u).powf(1.5);
        out.push((y - lo) * e);
    }
    normalize(out, 0.5)
}

fn summit() -> Vec<f32> {
    let n = len(2.6);
    // C6 E6 G6 C7, then the chord.
    let notes = [
        (1046.5, 0.0),
        (1318.5, 0.12),
        (1568.0, 0.24),
        (2093.0, 0.36),
    ];
    normalize(
        (0..n)
            .map(|i| {
                let t = i as f32 / RATE as f32;
                notes
                    .iter()
                    .map(|&(f, t0)| bell(f, t - t0) + 0.5 * bell(f * 0.5, t - 0.55))
                    .sum::<f32>()
            })
            .collect(),
        0.5,
    )
}

/// A gust of wind (7 s, fading in and out): the game plays one every
/// 5.5 s as a sound, overlapping, so it's an ambience of its own and never
/// takes the music channel (the family's imported music).
fn wind() -> Vec<f32> {
    let mut nz = Noise(53);
    let n = len(7.0);
    let raw: Vec<f32> = (0..n).map(|_| nz.next()).collect();
    let band = lowpass(&highpass(&raw, 250.0), 1200.0);
    let fade = len(1.5) as f32;
    let shape = |i: usize| {
        let t = i as f32 / n as f32;
        let e = (i as f32 / fade).min(1.0).min((n - i) as f32 / fade);
        let e = e * e * (3.0 - 2.0 * e);
        e * (0.7 + 0.3 * (TAU * 1.5 * t).sin())
    };
    let out: Vec<f32> = (0..n).map(|i| band[i] * shape(i)).collect();
    let m = out.iter().fold(0.0f32, |a, &v| a.max(v.abs())).max(1e-6);
    out.iter().map(|v| v * 0.3 / m).collect()
}

pub fn sounds() -> Vec<(&'static str, Vec<f32>)> {
    vec![
        ("grip.wav", grip(0)),
        ("grip2.wav", grip(1)),
        ("grip3.wav", grip(2)),
        ("step.wav", step(0)),
        ("step2.wav", step(1)),
        ("step3.wav", step(2)),
        ("clip.wav", clip()),
        ("chalk.wav", chalk()),
        ("ledge.wav", ledge()),
        ("whoosh.wav", whoosh()),
        ("summit.wav", summit()),
        ("wind.wav", wind()),
    ]
}

fn wav(samples: &[f32]) -> Vec<u8> {
    let data = (samples.len() * 2) as u32;
    let mut b = Vec::with_capacity(44 + data as usize);
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + data).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&RATE.to_le_bytes());
    b.extend_from_slice(&(RATE * 2).to_le_bytes());
    b.extend_from_slice(&2u16.to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&data.to_le_bytes());
    for &v in samples {
        b.extend_from_slice(&((v.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    b
}

fn asset(name: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("assets")
        .join(name)
}

#[test]
#[ignore]
fn make_sounds() {
    std::fs::create_dir_all(asset("")).unwrap();
    for (name, s) in sounds() {
        std::fs::write(asset(name), wav(&s)).unwrap();
    }
}

/// Every sound is in the package, soft (never clipping), and the wind
/// loops without a click.
#[test]
fn the_sounds_are_there_and_soft() {
    for (name, s) in sounds() {
        let b = std::fs::read(asset(name)).unwrap_or_else(|_| panic!("{name} (make_sounds)"));
        assert_eq!(
            b.len(),
            44 + s.len() * 2,
            "{name} is stale: run make_sounds"
        );
        let peak = s.iter().fold(0.0f32, |a, &v| a.max(v.abs()));
        assert!(peak > 0.05 && peak <= 0.61, "{name}: peak {peak}");
    }
    let w = wind();
    assert!(
        w[0].abs() < 0.01 && w[w.len() - 1].abs() < 0.01,
        "the wind gust clicks"
    );
}
