//! Synthesizes the cooking game's sounds and music into
//! game-modules/kitchen/assets/ (16-bit mono WAV). Everything is made from
//! code (no samples), so it is ours to ship.
//!
//! - chop.wav: a knife through a vegetable onto a wooden board (a crisp snap
//!   and a woody knock).
//! - sizzle.wav: something landing in a hot pan (a burst of hiss).
//! - flip.wav: a quick whoosh (pancakes and burgers in the air).
//! - plop.wav: soft dough set on a tray / an ingredient into the bowl.
//! - pour.wav: flour or sugar poured in (a soft sandy hiss).
//! - stir.wav: a spoon scraping round a bowl.
//! - ding.wav: the kitchen timer bell (done!).
//! - music.wav: an easy kitchen-radio loop (C major, 100 bpm, swung):
//!   walking bass, brushed snare, warm electric-piano chords and a whistled
//!   tune in the second half. Seamless, at 22.05 kHz.
//!
//! usage: cargo run --release --bin kitchen_sounds [-- --out DIR]
//! (from tools/assetgen)

use std::f64::consts::PI;
use std::path::Path;

use assetgen::*;

const SR: f64 = 44100.0;
const MR: f64 = 22050.0;
const BPM: f64 = 100.0;
const BEAT: f64 = 60.0 / BPM;
const BARS: usize = 8;

fn save(dir: &Path, name: &str, x: &[f64], rate: f64, gain: f64) {
    save_wav(dir, name, &normalize(x, gain), rate as u32);
}

fn env(n: usize, rate: f64, attack: f64, release: f64, curve: f64) -> Vec<f64> {
    env_ar(n, rate, attack, release, curve)
}

fn secs(s: f64) -> Vec<f64> {
    t(s, SR)
}

fn note(m: i32) -> f64 {
    440.0 * 2f64.powf((m - 69) as f64 / 12.0)
}

/// Swung eighths: the off-beat a little late.
fn swing(b: f64) -> f64 {
    let whole = b.div_euclid(1.0);
    let frac = b.rem_euclid(1.0);
    whole
        + if (frac - 0.5).abs() < 1e-6 {
            0.62
        } else {
            frac
        }
}

fn epiano(freq: f64, length: f64) -> Vec<f64> {
    let t = arange_t((length * MR) as usize, MR);
    let e = env(t.len(), MR, 0.004, length * 0.6, 2.5);
    t.iter()
        .zip(&e)
        .map(|(t, e)| {
            (2.0 * PI * freq * t + 0.8 * (2.0 * PI * freq * t).sin() * (-t * 6.0).exp()).sin() * e
        })
        .collect()
}

fn whistle(rng: &mut Rng, freq: f64, length: f64) -> Vec<f64> {
    let t = arange_t((length * MR) as usize, MR);
    let f: Vec<f64> = t
        .iter()
        .map(|t| freq * (1.0 + 0.006 * (2.0 * PI * 5.5 * t).sin()))
        .collect();
    let s = phase_sin(&f, MR);
    let breath = lowpass(&rng.standard_normal_n(t.len()), 3000.0, MR, 2);
    let e = env(t.len(), MR, 0.04, length * 0.8, 1.5);
    (0..t.len())
        .map(|i| (s[i] + 0.08 * breath[i]) * e[i])
        .collect()
}

fn main() {
    let dir = out_dir("kitchen");
    let mut rng = Rng::new(11);

    // --- Effects (44.1 kHz) -------------------------------------------------
    let t = secs(0.22);
    let n = t.len();
    let snap = mul(
        &highpass(&rng.standard_normal_n(n), 2500.0, SR, 2),
        &env(n, SR, 0.0005, 0.012, 5.0),
    );
    let ek = env(n, SR, 0.001, 0.06, 4.0);
    let chop: Vec<f64> = (0..n)
        .map(|i| {
            let mut k = 0.0;
            for (f, a) in [(190.0, 1.0), (420.0, 0.45), (870.0, 0.2)] {
                k += (2.0 * PI * f * t[i]).sin() * a;
            }
            0.7 * snap[i] + k * ek[i]
        })
        .collect();
    save(&dir, "chop.wav", &chop, SR, 0.8);

    let t = secs(1.1);
    let n = t.len();
    let hiss = bandpass(&rng.standard_normal_n(n), 2500.0, 9000.0, SR, 2);
    let hits = rng.random_n(n);
    let amp = rng.uniform_n(-1.0, 1.0, n);
    let crackle: Vec<f64> = hits
        .iter()
        .zip(&amp)
        .map(|(h, a)| if *h < 0.004 { *a } else { 0.0 })
        .collect();
    let c = highpass(&crackle, 1500.0, SR, 2);
    let e = env(n, SR, 0.01, 0.5, 2.5);
    let sizzle: Vec<f64> = (0..n).map(|i| (hiss[i] * 0.6 + c[i]) * e[i]).collect();
    save(&dir, "sizzle.wav", &sizzle, SR, 0.55);

    let t = secs(0.35);
    let last = t[t.len() - 1];
    let sweep = bandpass(&rng.standard_normal_n(t.len()), 300.0, 2400.0, SR, 2);
    let flip: Vec<f64> = sweep
        .iter()
        .zip(&t)
        .map(|(v, t)| {
            let s = (PI * t / last).sin();
            v * (s * s)
        })
        .collect();
    save(&dir, "flip.wav", &flip, SR, 0.6);

    let t = secs(0.18);
    let freq: Vec<f64> = t.iter().map(|t| 300.0 * (-t * 9.0).exp() + 90.0).collect();
    save(
        &dir,
        "plop.wav",
        &mul(&phase_sin(&freq, SR), &env(t.len(), SR, 0.002, 0.07, 3.5)),
        SR,
        0.7,
    );

    let t = secs(0.8);
    let n = t.len();
    let sand = lowpass(
        &highpass(&rng.standard_normal_n(n), 1200.0, SR, 2),
        6000.0,
        SR,
        2,
    );
    let grain = rng.standard_normal_n(n);
    let pour: Vec<f64> = (0..n)
        .map(|i| {
            sand[i] * (1.0 + 0.3 * grain[i]) * (PI * clip(t[i] / 0.8, 0.0, 1.0)).sin().powf(0.7)
        })
        .collect();
    save(&dir, "pour.wav", &pour, SR, 0.5);

    let t = secs(0.6);
    let last = t[t.len() - 1];
    let s = bandpass(&rng.standard_normal_n(t.len()), 900.0, 3200.0, SR, 2);
    let stir: Vec<f64> = (0..t.len())
        .map(|i| s[i] * (0.6 + 0.4 * (2.0 * PI * 7.0 * t[i]).sin()) * (PI * t[i] / last).sin())
        .collect();
    save(&dir, "stir.wav", &stir, SR, 0.45);

    let t = secs(1.6);
    let e = env(t.len(), SR, 0.001, 0.7, 3.0);
    let ding: Vec<f64> = t
        .iter()
        .zip(&e)
        .map(|(t, e)| {
            let mut b = 0.0;
            for (m, a) in [(1.0, 1.0), (2.0, 0.35), (2.76, 0.25), (5.4, 0.08)] {
                b += (2.0 * PI * 1760.0 * m * t).sin() * a;
            }
            b * e
        })
        .collect();
    save(&dir, "ding.wav", &ding, SR, 0.6);

    // --- Music (22.05 kHz) --------------------------------------------------
    let total = (BARS as f64 * 4.0 * BEAT * MR) as usize;
    let mut mix = Loop::new(total);
    let at = |beats: f64| (beats * BEAT * MR) as usize;
    // C Am Dm G, twice; chord tones as offsets from the root.
    let chords: [(i32, [i32; 3]); 4] = [
        (48, [4, 7, 11]),
        (45, [3, 7, 10]),
        (50, [3, 7, 10]),
        (43, [4, 7, 10]),
    ];
    for bar in 0..BARS {
        let (root, tones) = chords[bar % 4];
        let bar4 = (bar * 4) as f64;
        // Electric piano: a comped chord on 1 and the "and" of 2.
        for (a, length) in [(0.0, 1.4), (1.5, 1.0)] {
            for (k, tone) in tones.iter().enumerate() {
                mix.place(
                    &epiano(note(root + 12 + tone), length * BEAT),
                    at(swing(bar4 + a) + k as f64 * 0.01),
                    0.12,
                );
            }
        }
        // Walking bass, a note per beat.
        let walk = [
            root - 12,
            root - 12 + 4,
            root - 12 + 7,
            root - 12 + if bar % 2 == 0 { 9 } else { 5 },
        ];
        for (b, m) in walk.iter().enumerate() {
            let t = arange_t((0.9 * BEAT * MR) as usize, MR);
            let f = note(*m);
            let e = env(t.len(), MR, 0.005, 0.5 * BEAT, 2.0);
            let tone: Vec<f64> = t
                .iter()
                .zip(&e)
                .map(|(t, e)| ((2.0 * PI * f * t).sin() + 0.3 * (4.0 * PI * f * t).sin()) * e)
                .collect();
            mix.place(&tone, at(bar4 + b as f64), 0.4);
        }
        // Brushes: swish on 2 and 4, soft taps on the swung eighths.
        for b in 0..8 {
            let n = (0.09 * MR) as usize;
            let hit = mul(
                &bandpass(&rng.standard_normal_n(n), 1500.0, 7000.0, MR, 2),
                &env(n, MR, 0.003, 0.05, 3.0),
            );
            mix.place(
                &hit,
                at(swing(bar4 + b as f64 * 0.5)),
                if b % 4 == 2 { 0.06 } else { 0.025 },
            );
        }
        for b in [0.0, 2.0] {
            let t = arange_t((0.2 * MR) as usize, MR);
            let f: Vec<f64> = t.iter().map(|t| 55.0 + 45.0 * (-t * 30.0).exp()).collect();
            let kick = mul(&phase_sin(&f, MR), &env(t.len(), MR, 0.002, 0.12, 3.0));
            mix.place(&kick, at(bar4 + b), 0.22);
        }
        // Second half: a whistled tune.
        if bar >= 4 {
            let tune: &[(f64, i32, f64)] = match bar {
                4 => &[(0.0, 76, 1.5), (1.5, 79, 0.5), (2.0, 84, 2.0)],
                5 => &[(0.0, 81, 1.0), (1.0, 79, 1.0), (2.0, 76, 2.0)],
                6 => &[
                    (0.0, 77, 1.5),
                    (1.5, 81, 0.5),
                    (2.0, 84, 1.0),
                    (3.0, 83, 1.0),
                ],
                _ => &[(0.0, 79, 1.5), (1.5, 76, 0.5), (2.0, 74, 2.0)],
            };
            for &(a, m, length) in tune {
                let w = whistle(&mut rng, note(m), length * BEAT);
                mix.place(&w, at(swing(bar4 + a)), 0.1);
            }
        }
    }
    save(
        &dir,
        "music.wav",
        &mix.wrapped(|x| lowpass(x, 7000.0, MR, 2)),
        MR,
        0.5,
    );
}
