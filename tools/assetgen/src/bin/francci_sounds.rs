//! Synthesises Francci's hit sound (original, no samples) into
//! game-modules/francci/assets/ (16-bit mono WAV, 22.05 kHz):
//!
//! - spark.wav: a met slash: a soft rising blip into a gentle bell (A5 + E6)
//!   with a faint low-passed crackle. (Since 2026-11-09 Francci's feedback
//!   is restrained, so only this one ships; zap() and surge(), the louder
//!   v0.4 sounds, are kept here and written only with `--all`.)
//!
//! usage: cargo run --release --bin francci_sounds [-- --out DIR] [--all]
//! (from tools/assetgen)

use std::path::Path;

use assetgen::*;

const SR: f64 = 22050.0;

fn save(dir: &Path, name: &str, x: &[f64], gain: f64) {
    let p = peak(x);
    let p = if p == 0.0 { 1.0 } else { p };
    let mut x: Vec<f64> = x.iter().map(|v| v / p * gain).collect();
    let fade = (0.006 * SR) as usize;
    let n = x.len();
    for (i, f) in linspace(0.0, 1.0, fade).iter().enumerate() {
        x[i] *= f;
    }
    for (i, f) in linspace(1.0, 0.0, fade).iter().enumerate() {
        x[n - fade + i] *= f;
    }
    save_wav(dir, name, &x, SR as u32);
}

fn lp(x: &[f64], fc: f64) -> Vec<f64> {
    lowpass(x, fc, SR, 2)
}

fn hp(x: &[f64], fc: f64) -> Vec<f64> {
    highpass(x, fc, SR, 2)
}

/// A sine gliding from f0 to f1 over dur, then dying fast.
fn blip(k: &[f64], f0: f64, f1: f64, dur: f64) -> Vec<f64> {
    let f: Vec<f64> = k
        .iter()
        .map(|v| f0 * (f1 / f0).powf(clip(v / dur, 0.0, 1.0)))
        .collect();
    cumsum(&f)
        .iter()
        .zip(k)
        .map(|(c, v)| (2.0 * std::f64::consts::PI * c / SR).sin() * (-v * 18.0).exp())
        .collect()
}

fn bell(k: &[f64], freqs: &[f64], decay: f64) -> Vec<f64> {
    let mut out = vec![0.0; k.len()];
    for (i, f) in freqs.iter().enumerate() {
        let i = i as f64;
        for (o, v) in out.iter_mut().zip(k) {
            *o += (2.0 * std::f64::consts::PI * f * v).sin() * (-v * decay * (1.0 + i * 0.6)).exp()
                / (1.0 + i);
        }
    }
    out
}

/// Sparse little clicks (electricity), low-passed so they stay soft.
fn crackle(rng: &mut Rng, k: &[f64], until: f64, density: f64, fc: f64) -> Vec<f64> {
    let mut x = vec![0.0; k.len()];
    let n = (until * SR) as usize;
    let hits: Vec<usize> = rng
        .random_n(n)
        .iter()
        .enumerate()
        .filter(|(_, r)| **r < density)
        .map(|(i, _)| i)
        .collect();
    let signs = rng.choice_n(&[-1.0, 1.0], hits.len());
    for (i, s) in hits.iter().zip(signs) {
        x[*i] = s;
    }
    let x = lp(&hp(&x, 1500.0), fc);
    x.iter()
        .zip(k)
        .map(|(v, t)| v * (-t * 14.0).exp())
        .collect()
}

fn spark(dir: &Path, rng: &mut Rng) {
    let k = t(0.34, SR);
    let b = blip(&k, 660.0, 990.0, 0.03);
    let be = bell(&k, &[880.0, 1318.5], 11.0);
    let c = crackle(rng, &k, 0.06, 0.04, 3500.0);
    let x: Vec<f64> = (0..k.len())
        .map(|i| 0.5 * b[i] + 0.7 * be[i] * clip(k[i] / 0.004, 0.0, 1.0) + 0.2 * c[i])
        .collect();
    save(dir, "spark.wav", &lp(&x, 5500.0), 0.7);
}

fn zap(rng: &mut Rng) -> Vec<f64> {
    let k = t(0.42, SR);
    let b = blip(&k, 880.0, 1760.0, 0.035);
    let be = bell(&k, &[1318.5, 1975.5, 2637.0], 9.0);
    let c = crackle(rng, &k, 0.09, 0.05, 4500.0);
    let x: Vec<f64> = (0..k.len())
        .map(|i| 0.55 * b[i] + 0.8 * be[i] * clip(k[i] / 0.004, 0.0, 1.0) + 0.35 * c[i])
        .collect();
    lp(&x, 7000.0)
}

fn surge() -> Vec<f64> {
    let k = t(1.1, SR);
    let rise = 0.55;
    let f: Vec<f64> = k
        .iter()
        .map(|v| 220.0 * 4f64.powf(clip(v / rise, 0.0, 1.0)))
        .collect();
    let phase: Vec<f64> = cumsum(&f)
        .iter()
        .map(|c| 2.0 * std::f64::consts::PI * c / SR)
        .collect();
    let x: Vec<f64> = (0..k.len())
        .map(|i| {
            let mut buzz = 0.0;
            for h in [1.0, 2.0, 3.0, 5.0] {
                buzz += (phase[i] * h).sin() / h;
            }
            let trem = 0.75 + 0.25 * (2.0 * std::f64::consts::PI * 16.0 * k[i]).sin();
            let env = clip(k[i] / rise, 0.0, 1.0).powf(1.5) * (-(k[i] - rise).max(0.0) * 9.0).exp();
            buzz * trem * env
        })
        .collect();
    let mut x: Vec<f64> = lp(&x, 3000.0).iter().map(|v| v * 0.6).collect();
    for (i, v) in x.iter_mut().enumerate() {
        let c = (k[i] - rise + 0.03).max(0.0);
        let mut chord = 0.0;
        for fr in [1046.5, 1318.5, 1568.0, 2093.0] {
            chord += (2.0 * std::f64::consts::PI * fr * c).sin();
        }
        let on = if k[i] > rise - 0.03 { 1.0 } else { 0.0 };
        let shimmer = 0.75 + 0.25 * (2.0 * std::f64::consts::PI * 7.0 * c).sin();
        *v += 0.32 * (chord * (-c * 4.5).exp() * on) * shimmer;
    }
    lp(&x, 6500.0)
}

fn main() {
    let dir = out_dir("francci");
    let all = std::env::args().any(|a| a == "--all");
    let mut rng = Rng::new(23);
    // zap() runs first even when it isn't written: the shipped spark.wav
    // was made with the random stream after zap's crackle.
    let z = zap(&mut rng);
    if all {
        save(&dir, "zap.wav", &z, 0.8);
    }
    spark(&dir, &mut rng);
    if all {
        save(&dir, "surge.wav", &surge(), 0.75);
    }
}
