//! Synthesises Francci Redux's sound effects (original, no samples) into
//! game-modules/francci-redux/assets/ (16-bit mono WAV, 22.05 kHz):
//!
//! - fr_hit0..3.wav: a met move, one per direction family (up, down,
//!   sideways, diagonal): a bright plucked bell on a note of the A major
//!   pentatonic (A5, E5, C#6, B5) with a soft airy swish, so a run of moves
//!   plays a little tune and never clashes with the music.
//! - fr_pose.wav: "Strike a pose!": a camera shutter click, then a shimmering
//!   major chord that rises.
//! - fr_chorus.wav: the chorus arrives: a short airy riser into a sparkle.
//!
//! usage: cargo run --release --bin francci_redux_sounds [-- --out DIR]
//! (from tools/assetgen)

use std::f64::consts::PI;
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

fn tt(secs: f64) -> Vec<f64> {
    t(secs, SR)
}

fn band(x: &[f64], lo: f64, hi: f64) -> Vec<f64> {
    bandpass(x, lo, hi, SR, 2)
}

fn bell(f: f64, secs: f64, decay: f64) -> Vec<f64> {
    tt(secs)
        .iter()
        .map(|t| {
            let env = (-t / decay).exp() * (1.0 - (-t / 0.003).exp());
            // A bell: the fundamental, a bright inharmonic partial, a soft octave.
            env * ((2.0 * PI * f * t).sin()
                + 0.35 * (2.0 * PI * f * 2.76 * t).sin() * (-t / (decay * 0.4)).exp()
                + 0.25 * (2.0 * PI * f * 2.0 * t).sin())
        })
        .collect()
}

fn hit(rng: &mut Rng, f: f64) -> Vec<f64> {
    let tt = tt(0.6);
    let s = band(&rng.standard_normal_n(tt.len()), 2500.0, 7000.0);
    let b = bell(f, 0.6, 0.18);
    (0..tt.len())
        .map(|i| b[i] + s[i] * (-tt[i] / 0.05).exp() * 0.25)
        .collect()
}

fn pose(rng: &mut Rng) -> Vec<f64> {
    let tt = tt(1.4);
    let mut click = vec![0.0; tt.len()];
    let n = (0.012 * SR) as usize;
    for start in [0, (0.045 * SR) as usize] {
        let b = band(&rng.standard_normal_n(n), 1500.0, 6000.0);
        let l = linspace(1.0, 0.0, n);
        for i in 0..n {
            click[start + i] += b[i] * l[i];
        }
    }
    let mut chord = vec![0.0; tt.len()];
    for f in [880.0, 1108.7, 1318.5, 1760.0] {
        for (c, b) in chord.iter_mut().zip(bell(f, 1.4, 0.55)) {
            *c += b;
        }
    }
    (0..tt.len())
        .map(|i| {
            let t = tt[i];
            let rise = 1.0 + 0.03 * t;
            let shimmer = (2.0 * PI * 2637.0 * rise * t).sin()
                * 0.15
                * (-t / 0.5).exp()
                * (0.5 + 0.5 * (2.0 * PI * 9.0 * t).sin());
            click[i] * 1.2 + chord[i] * 0.35 + shimmer
        })
        .collect()
}

fn chorus(rng: &mut Rng) -> Vec<f64> {
    let tt = tt(1.1);
    let n = tt.len();
    let up: Vec<f64> = tt.iter().map(|t| clip(t / 0.8, 0.0, 1.0)).collect();
    let noise = rng.standard_normal_n(n);
    let b = band(&noise, 800.0, 6000.0);
    let f: Vec<f64> = up.iter().map(|u| 400.0 + 1400.0 * (u * u)).collect();
    let ps = phase_sin(&f, SR);
    (0..n)
        .map(|i| {
            let t = tt[i];
            let u2 = up[i] * up[i];
            let w = if t < 0.85 {
                1.0
            } else {
                (-(t - 0.85) / 0.05).exp()
            };
            let riser = b[i] * u2 * 0.5 * w;
            let sweep = ps[i] * u2 * 0.25 * if t < 0.85 { 1.0 } else { 0.0 };
            let tail = t - 0.8;
            let mut sp = 0.0;
            for f in [1760.0, 2217.5, 2637.0] {
                sp += (2.0 * PI * f * tail).sin()
                    * (-tail.max(0.0) / 0.2).exp()
                    * if tail > 0.0 { 1.0 } else { 0.0 };
            }
            riser + sweep + sp * 0.3
        })
        .collect()
}

fn main() {
    let dir = out_dir("francci-redux");
    let mut rng = Rng::new(31);
    for (i, f) in [1760.0, 1318.5, 2217.5, 1975.5].iter().enumerate() {
        let h = hit(&mut rng, *f);
        save(&dir, &format!("fr_hit{i}.wav"), &h, 0.8);
    }
    let p = pose(&mut rng);
    save(&dir, "fr_pose.wav", &p, 0.85);
    let c = chorus(&mut rng);
    save(&dir, "fr_chorus.wav", &c, 0.75);
}
