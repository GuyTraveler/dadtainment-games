//! Synthesizes Play Place's balloon sounds and music into
//! game-modules/play-place/assets/ (16-bit mono WAV). Everything is made
//! from code (no samples), so it is ours to ship.
//!
//! - bop.wav, bop2.wav: a balloon bopped up, a rubbery "bwop" (two pitches,
//!   so a run of bops doesn't sound mechanical).
//! - boing.wav: a balloon bouncing softly off the floor.
//! - music.wav: a light, bouncy loop (F major, 108 bpm, F Dm Bb C): plucked
//!   ukulele strums, a round bass, a glockenspiel tune in the second half and
//!   a shaker. Seamless (tails wrap round), at 22.05 kHz to keep it small.
//!
//! usage: cargo run --release --bin play_place_sounds [-- --out DIR]
//! (from tools/assetgen)

use std::f64::consts::PI;
use std::path::Path;

use assetgen::*;

const SR: f64 = 44100.0;
const MR: f64 = 22050.0;
const BPM: f64 = 108.0;
const BEAT: f64 = 60.0 / BPM;
const BARS: usize = 8;

fn save(dir: &Path, name: &str, x: &[f64], rate: f64, gain: f64) {
    save_wav(dir, name, &normalize(x, gain), rate as u32);
}

fn env(n: usize, rate: f64, attack: f64, release: f64, curve: f64) -> Vec<f64> {
    env_ar(n, rate, attack, release, curve)
}

/// A rubbery up-chirp with a soft thump under it.
fn bop(base: f64) -> Vec<f64> {
    let n = (0.2 * SR) as usize;
    let t = arange_t(n, SR);
    let freq: Vec<f64> = t
        .iter()
        .map(|t| base * (1.0 + 0.6 * (1.0 - (-t * 40.0).exp())))
        .collect();
    let chirp = mul(&phase_sin(&freq, SR), &env(n, SR, 0.004, 0.09, 3.5));
    let e2 = env(n, SR, 0.002, 0.04, 4.0);
    let f2: Vec<f64> = freq.iter().map(|f| f * 2.01).collect();
    let sq = phase_sin(&f2, SR);
    let e3 = env(n, SR, 0.004, 0.05, 4.0);
    (0..n)
        .map(|i| chirp[i] + 0.6 * ((2.0 * PI * 140.0 * t[i]).sin() * e2[i]) + sq[i] * e3[i] * 0.25)
        .collect()
}

struct Mix {
    lp: Loop,
}

impl Mix {
    fn place(&mut self, sig: &[f64], at_beats: f64, gain: f64) {
        self.lp.place(sig, (at_beats * BEAT * MR) as usize, gain);
    }
}

fn note(m: i32) -> f64 {
    440.0 * 2f64.powf((m - 69) as f64 / 12.0)
}

/// Karplus-Strong: a plucked nylon string (a ukulele-ish strum).
fn pluck(rng: &mut Rng, freq: f64, secs: f64) -> Vec<f64> {
    let n = (secs * MR) as usize;
    let period = 2.max((MR / freq) as usize);
    let mut buf = rng.uniform_n(-1.0, 1.0, period);
    let mut out = vec![0.0; n];
    for (i, o) in out.iter_mut().enumerate() {
        *o = buf[i % period];
        buf[i % period] = 0.5 * (buf[i % period] + buf[(i + 1) % period]) * 0.996;
    }
    mul(
        &lowpass(&out, 3500.0, MR, 2),
        &env(n, MR, 0.002, secs * 0.6, 2.0),
    )
}

fn bell(freq: f64, secs: f64) -> Vec<f64> {
    let t = arange_t((secs * MR) as usize, MR);
    let e = env(t.len(), MR, 0.003, secs * 0.5, 3.5);
    t.iter()
        .zip(&e)
        .map(|(t, e)| {
            let mut s = 0.0;
            for (m, a) in [(1.0, 1.0), (2.76, 0.4), (5.4, 0.15)] {
                s += (2.0 * PI * freq * m * t).sin() * a;
            }
            s * e
        })
        .collect()
}

fn main() {
    let dir = out_dir("play-place");
    let mut rng = Rng::new(5);

    // --- Effects (44.1 kHz) -------------------------------------------------
    save(&dir, "bop.wav", &bop(380.0), SR, 0.7);
    save(&dir, "bop2.wav", &bop(470.0), SR, 0.7);

    let n = (0.5 * SR) as usize;
    let t = arange_t(n, SR);
    let wobble: Vec<f64> = t
        .iter()
        .map(|t| 190.0 + 45.0 * (2.0 * PI * 16.0 * t).sin() * (-t * 6.0).exp())
        .collect();
    let boing = mul(&phase_sin(&wobble, SR), &env(n, SR, 0.003, 0.25, 3.0));
    save(&dir, "boing.wav", &lowpass(&boing, 2500.0, SR, 2), SR, 0.55);

    // --- Music (22.05 kHz) --------------------------------------------------
    let total = (BARS as f64 * 4.0 * BEAT * MR) as usize;
    let mut mix = Mix {
        lp: Loop::new(total),
    };
    // F, Dm, Bb, C (roots as MIDI notes, chord tones above).
    let chords: [(i32, [i32; 3]); 4] = [
        (53, [0, 4, 7]),
        (50, [0, 3, 7]),
        (46, [0, 4, 7]),
        (48, [0, 4, 7]),
    ];
    let mut plucks: Vec<(i32, Vec<f64>)> = Vec::new();
    for bar in 0..BARS {
        let (root, tones) = chords[bar % 4];
        let bar4 = (bar * 4) as f64;
        // Ukulele strums on the off-beats ("and" of each beat), a down-up feel.
        for b in 0..4 {
            for (k, tone) in tones.iter().enumerate() {
                let m = root + 12 + tone;
                if !plucks.iter().any(|(key, _)| *key == m) {
                    let p = pluck(&mut rng, note(m), BEAT * 0.9);
                    plucks.push((m, p));
                }
                let sig = plucks.iter().find(|(key, _)| *key == m).unwrap().1.clone();
                mix.place(&sig, (bar * 4 + b) as f64 + 0.5 + k as f64 * 0.015, 0.16);
            }
        }
        // Round bass on 1 and 3, a walk-up on 4.
        for (at, m, length) in [
            (0.0, root - 12, 1.6),
            (2.0, root - 12 + 7, 1.6),
            (3.5, root - 12 + 5, 0.45),
        ] {
            let t = arange_t((length * BEAT * MR) as usize, MR);
            let f = note(m);
            let tri: Vec<f64> = t
                .iter()
                .map(|t| 2.0 / PI * (2.0 * PI * f * t).sin().asin())
                .collect();
            mix.place(
                &mul(&tri, &env(t.len(), MR, 0.01, length * BEAT * 0.7, 2.0)),
                bar4 + at,
                0.42,
            );
        }
        // Shaker on the eighths, a soft kick on 1 and 3.
        for s in 0..8 {
            let n = (0.04 * MR) as usize;
            let sh = mul(
                &highpass(&rng.standard_normal_n(n), 5000.0, MR, 2),
                &env(n, MR, 0.001, 0.012, 5.0),
            );
            mix.place(
                &sh,
                bar4 + s as f64 * 0.5,
                if s % 2 == 1 { 0.05 } else { 0.03 },
            );
        }
        for b in [0.0, 2.0] {
            let t = arange_t((0.25 * MR) as usize, MR);
            let f: Vec<f64> = t.iter().map(|t| 50.0 + 60.0 * (-t * 35.0).exp()).collect();
            let kick = mul(&phase_sin(&f, MR), &env(t.len(), MR, 0.002, 0.15, 3.0));
            mix.place(&kick, bar4 + b, 0.3);
        }
        // Second half: a glockenspiel tune.
        if bar >= 4 {
            let tune: &[(f64, i32)] = match bar {
                4 => &[(0.0, 77), (1.0, 81), (2.0, 84), (3.0, 81)],
                5 => &[(0.0, 79), (1.5, 77), (2.0, 74)],
                6 => &[(0.0, 74), (1.0, 77), (2.0, 82), (3.0, 81)],
                _ => &[(0.0, 79), (1.0, 76), (2.0, 72), (3.0, 79)],
            };
            for &(at, m) in tune {
                mix.place(&bell(note(m), BEAT * 1.5), bar4 + at, 0.12);
            }
        }
    }
    save(
        &dir,
        "music.wav",
        &mix.lp.wrapped(|x| lowpass(x, 8000.0, MR, 2)),
        MR,
        0.5,
    );
}
