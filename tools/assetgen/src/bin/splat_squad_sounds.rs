//! Synthesizes Splat Squad's sounds into game-modules/splat-squad/assets/
//! (16-bit mono WAV, 44.1 kHz). Like the other sound generators, everything
//! is made from code (no samples), so it is ours to ship.
//!
//! - throw.wav: a balloon whooshing off the hand (a rising band of air).
//! - splat1.wav .. splat3.wav: a paint balloon bursting on a wall: a rubber
//!   pop, a wet slap and a patter of droplets (three, so a run of throws
//!   doesn't sound mechanical).
//! - wave.wav: the paint wave: a rolling surge that breaks into a splash.
//! - refill.wav: paint glugging into the bucket at the tap.
//! - wake.wav: a landmark waking up: a bright rising chime (C major).
//!
//! usage: cargo run --release --bin splat_squad_sounds [-- --out DIR]
//! (from tools/assetgen)

use std::f64::consts::PI;
use std::path::Path;

use assetgen::*;

const SR: f64 = 44100.0;

fn save(dir: &Path, name: &str, x: &[f64], gain: f64) {
    save_wav(dir, name, &normalize(x, gain), SR as u32);
}

fn env(n: usize, attack: f64, release: f64, curve: f64) -> Vec<f64> {
    env_ar(n, SR, attack, release, curve)
}

fn lp(x: &[f64], fc: f64) -> Vec<f64> {
    lowpass(x, fc, SR, 2)
}

fn hp(x: &[f64], fc: f64) -> Vec<f64> {
    highpass(x, fc, SR, 2)
}

fn bp(x: &[f64], lo: f64, hi: f64) -> Vec<f64> {
    bandpass(x, lo, hi, SR, 2)
}

fn secs(s: f64) -> Vec<f64> {
    t(s, SR)
}

fn splat(seed: u64, pitch: f64) -> Vec<f64> {
    let mut r = Rng::new(seed);
    let t = secs(0.55);
    let n = t.len();
    // The balloon's rubber pop: a short bright click with a low body.
    let e1 = env(n, 0.001, 0.012, 6.0);
    let pop: Vec<f64> = r
        .standard_normal_n(n)
        .iter()
        .zip(&e1)
        .map(|(a, b)| a * b)
        .collect();
    let pop_hp = hp(&pop, 1500.0);
    let e2 = env(n, 0.001, 0.05, 5.0);
    let pop: Vec<f64> = (0..n)
        .map(|i| pop_hp[i] * 0.6 + (2.0 * PI * 140.0 * pitch * t[i]).sin() * e2[i] * 0.8)
        .collect();
    // The paint slapping the wall: filtered noise falling in pitch.
    let slap = lp(&r.standard_normal_n(n), 1800.0 * pitch);
    let e3 = env(n, 0.004, 0.09, 4.0);
    let e4 = env(n, 0.002, 0.12, 4.0);
    let thump: Vec<f64> = (0..n)
        .map(|i| (2.0 * PI * (90.0 * pitch) * t[i] * (1.0 - 0.4 * t[i])).sin() * e4[i])
        .collect();
    // Droplets pattering down after it.
    let mut drops = vec![0.0; n];
    for _ in 0..9 {
        let at = (r.uniform(0.06, 0.45) * SR) as usize;
        let f = r.uniform(1400.0, 3200.0);
        let d = secs(0.03);
        let ed = env(d.len(), 0.001, 0.012, 5.0);
        let blip: Vec<f64> = d
            .iter()
            .zip(&ed)
            .map(|(d, e)| (2.0 * PI * f * d * (1.0 - 2.5 * d)).sin() * e)
            .collect();
        let g = r.uniform(0.08, 0.2);
        add_at(&mut drops, at, &blip, g);
    }
    (0..n)
        .map(|i| pop[i] * 0.5 + slap[i] * e3[i] * 1.0 + thump[i] * 0.9 + drops[i])
        .collect()
}

fn main() {
    let dir = out_dir("splat-squad");
    let mut rng = Rng::new(11);

    // --- throw: air rushing past, rising as the arm comes down ----------
    let t = secs(0.32);
    let n = t.len();
    let noise = rng.standard_normal_n(n);
    let mut sweep = vec![0.0; n];
    for (k, (lo, hi)) in [(300.0, 900.0), (600.0, 1600.0), (1000.0, 2600.0)]
        .iter()
        .enumerate()
    {
        let f = bp(&noise, *lo, *hi);
        sweep[k * n / 3..(k + 1) * n / 3].copy_from_slice(&f[k * n / 3..(k + 1) * n / 3]);
    }
    let last = t[n - 1];
    let throw: Vec<f64> = lp(&sweep, 3000.0)
        .iter()
        .zip(&t)
        .map(|(v, t)| v * (PI * t / last).sin().powf(1.5))
        .collect();
    save(&dir, "throw.wav", &throw, 0.55);

    // --- splats: pop + wet slap + droplets --------------------------------
    save(&dir, "splat1.wav", &splat(1, 1.0), 0.75);
    save(&dir, "splat2.wav", &splat(2, 1.15), 0.75);
    save(&dir, "splat3.wav", &splat(3, 0.88), 0.75);

    // --- wave: a rolling surge that breaks into a splash ------------------
    let t = secs(1.3);
    let n = t.len();
    let e = env(n, 0.5, 0.5, 3.0);
    let s = lp(&rng.standard_normal_n(n), 700.0);
    let surge: Vec<f64> = (0..n)
        .map(|i| s[i] * clip(t[i] / 0.5, 0.0, 1.0) * e[i])
        .collect();
    let crash_at = (0.55 * SR) as usize;
    let mut crash = vec![0.0; n];
    let c = rng.standard_normal_n(n - crash_at);
    let ce = env(n - crash_at, 0.01, 0.35, 4.0);
    for (i, v) in bp(&c, 400.0, 4500.0).iter().enumerate() {
        crash[crash_at + i] = v * ce[i];
    }
    let er = env(n, 0.3, 0.6, 3.0);
    let wave: Vec<f64> = (0..n)
        .map(|i| surge[i] * 1.2 + crash[i] + (2.0 * PI * 60.0 * t[i]).sin() * er[i] * 0.5)
        .collect();
    save(&dir, "wave.wav", &wave, 0.7);

    // --- refill: glugs of thick paint into a bucket -----------------------
    let t = secs(0.9);
    let n = t.len();
    let mut glug = vec![0.0; n];
    for k in 0..6 {
        let at = ((0.02 + k as f64 * 0.14 + rng.uniform(0.0, 0.03)) * SR) as usize;
        let d = secs(0.11);
        let f0 = rng.uniform(170.0, 230.0);
        // A bubble: a tone that rises as it bursts.
        let e = env(d.len(), 0.005, 0.05, 4.0);
        let b: Vec<f64> = d
            .iter()
            .zip(&e)
            .map(|(d, e)| (2.0 * PI * f0 * d * (1.0 + 3.0 * d)).sin() * e)
            .collect();
        add_at(&mut glug, at, &b, 1.0);
    }
    let p = lp(&rng.standard_normal_n(n), 900.0);
    let e = env(n, 0.05, 0.6, 2.0);
    let refill: Vec<f64> = (0..n).map(|i| glug[i] + p[i] * 0.12 * e[i]).collect();
    save(&dir, "refill.wav", &refill, 0.6);

    // --- wake: a bright rising chime (C E G C) ----------------------------
    let t = secs(1.6);
    let n = t.len();
    let mut chime = vec![0.0; n];
    for (k, midi) in [72.0, 76.0, 79.0, 84.0].iter().enumerate() {
        let at = (k as f64 * 0.11 * SR) as usize;
        let f = 440.0 * 2f64.powf((midi - 69.0) / 12.0);
        let d = &t[..n - at];
        let e = env(d.len(), 0.004, 0.5, 3.0);
        for (i, d) in d.iter().enumerate() {
            let tone = (2.0 * PI * f * d).sin()
                + 0.35 * (2.0 * PI * 2.0 * f * d).sin()
                + 0.15 * (2.0 * PI * 3.01 * f * d).sin();
            chime[at + i] += tone * e[i];
        }
    }
    let s = hp(&rng.standard_normal_n(n), 6000.0);
    let e = env(n, 0.3, 0.6, 3.0);
    let wake: Vec<f64> = (0..n).map(|i| chime[i] + s[i] * e[i] * 0.05).collect();
    save(&dir, "wake.wav", &wake, 0.6);
}
