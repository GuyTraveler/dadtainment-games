//! Synthesizes Mech City's sounds and music into
//! game-modules/mech-city/assets/ (16-bit mono WAV). Like the other sound
//! generators, everything is made from code (no samples), so it is ours to
//! ship.
//!
//! Effects must be clear, not a rattle of per-event noise, so the
//! sounds are soft-edged and low, and the game rate-limits each kind.
//!
//! - thud.wav: a mech's foot coming down, a deep soft thump (quiet: it
//!   repeats with every step).
//! - impact.wav: a fist meeting concrete, a dull knock with a little grit.
//! - bonk.wav: a fist on a new building (it holds): a friendly hollow bonk.
//! - crumble.wav: a floor coming down, rubble tumbling (low, rolling).
//! - whoosh.wav: a dust plume billowing out as a building starts to go.
//! - slam.wav: a ground slam, a big low boom with a dust whoosh.
//! - swing.wav: a punch through the air, a short low whoosh.
//! - chime.wav: a new building complete, a warm three-note rising chime
//!   (soft attack, so a few in a row still sound pleasant).
//! - together.wav: both mechs pushing a tower, a bright major-chord swell.
//! - music.wav: a calm, sunny building-site groove (F major, 96 bpm): soft
//!   synth bass, a marimba ostinato, light kit, seamless.
//!
//! usage: cargo run --release --bin mech_city_sounds [-- --out DIR]
//! (from tools/assetgen)

use std::f64::consts::PI;
use std::path::Path;

use assetgen::*;

const SR: f64 = 44100.0;
const MR: f64 = 22050.0;
const BPM: f64 = 96.0;
const BEAT: f64 = 60.0 / BPM;
const BARS: usize = 8;

fn save(dir: &Path, name: &str, x: &[f64], rate: f64, gain: f64) {
    save_wav(dir, name, &normalize(x, gain), rate as u32);
}

fn env(n: usize, rate: f64, attack: f64, release: f64, curve: f64) -> Vec<f64> {
    env_ar(n, rate, attack, release, curve)
}

fn lp(x: &[f64], fc: f64, rate: f64) -> Vec<f64> {
    lowpass(x, fc, rate, 2)
}

fn hp(x: &[f64], fc: f64, rate: f64) -> Vec<f64> {
    highpass(x, fc, rate, 2)
}

fn bp(x: &[f64], lo: f64, hi: f64, rate: f64) -> Vec<f64> {
    hp(&lp(x, hi, rate), lo, rate)
}

fn note(m: i32) -> f64 {
    440.0 * 2f64.powf((m - 69) as f64 / 12.0)
}

/// A pitched-down sine thump with a low noise body.
fn boom(rng: &mut Rng, secs: f64, f0: f64, f1: f64, noise_cut: f64, noise_gain: f64) -> Vec<f64> {
    let n = (secs * SR) as usize;
    let t = arange_t(n, SR);
    let f: Vec<f64> = t
        .iter()
        .map(|t| f1 + (f0 - f1) * (-t * 18.0).exp())
        .collect();
    let body = mul(&phase_sin(&f, SR), &env(n, SR, 0.004, secs * 0.6, 3.0));
    let r = lp(&rng.standard_normal_n(n), noise_cut, SR);
    let e = env(n, SR, 0.002, secs * 0.4, 3.5);
    (0..n).map(|i| body[i] + r[i] * e[i] * noise_gain).collect()
}

fn whoosh(rng: &mut Rng, secs: f64, lo: f64, hi: f64, up: bool) -> Vec<f64> {
    let n = (secs * SR) as usize;
    let noise = rng.standard_normal_n(n);
    let mut out = vec![0.0; n];
    let steps = 24;
    for k in 0..steps {
        let (a, b) = (k * n / steps, (k + 1) * n / steps);
        let u = k as f64 / (steps - 1) as f64;
        let f = lo + (hi - lo) * if up { u } else { 1.0 - u };
        let fl = bp(&noise, f * 0.7, f * 1.3, SR);
        out[a..b].copy_from_slice(&fl[a..b]);
    }
    let w = linspace(0.0, PI, n);
    out.iter()
        .zip(&w)
        .map(|(o, w)| o * w.sin().powf(1.5))
        .collect()
}

fn tone(m: i32, secs: f64, harmonics: &[(f64, f64)], attack: f64, release: f64) -> Vec<f64> {
    let n = (secs * MR) as usize;
    let e = env(n, MR, attack, release, 3.0);
    (0..n)
        .map(|i| {
            let t = i as f64 / MR;
            let mut s = 0.0;
            for &(k, a) in harmonics {
                s += (2.0 * PI * note(m) * k * t).sin() * a;
            }
            s * e[i]
        })
        .collect()
}

fn main() {
    let dir = out_dir("mech-city");
    let mut rng = Rng::new(23);
    let r = &mut rng;

    // A footstep: deep and soft (no click), short.
    let b = boom(r, 0.45, 95.0, 38.0, 160.0, 1.6);
    save(&dir, "thud.wav", &lp(&b, 400.0, SR), SR, 0.55);

    // A fist on concrete: a dull knock plus a little grit.
    let n = (0.35 * SR) as usize;
    let knock = boom(r, 0.35, 160.0, 60.0, 600.0, 1.0);
    let g = bp(&r.standard_normal_n(n), 1500.0, 5000.0, SR);
    let e = env(n, SR, 0.001, 0.08, 4.0);
    let x: Vec<f64> = (0..n).map(|i| knock[i] + g[i] * e[i] * 0.35).collect();
    save(&dir, "impact.wav", &lp(&x, 3500.0, SR), SR, 0.6);

    // A friendly bonk on a new building (it holds).
    let n = (0.32 * SR) as usize;
    let t = arange_t(n, SR);
    let f1: Vec<f64> = t.iter().map(|t| 330.0 * (-t * 5.0).exp()).collect();
    let f2: Vec<f64> = t.iter().map(|t| 495.0 * (-t * 5.0).exp()).collect();
    let s1 = phase_sin(&f1, SR);
    let s2 = phase_sin(&f2, SR);
    let e1 = env(n, SR, 0.003, 0.14, 3.0);
    let e2 = env(n, SR, 0.003, 0.1, 3.0);
    let bonk: Vec<f64> = (0..n)
        .map(|i| s1[i] * e1[i] + s2[i] * e2[i] * 0.4)
        .collect();
    save(&dir, "bonk.wav", &lp(&bonk, 2200.0, SR), SR, 0.45);

    // A floor coming down: a low roll of many little impacts.
    let n = (1.4 * SR) as usize;
    let t = arange_t(n, SR);
    let mut roll: Vec<f64> = lp(&r.standard_normal_n(n), 220.0, SR)
        .iter()
        .zip(&t)
        .map(|(v, t)| v * 3.0 * (-t * 2.2).exp())
        .collect();
    for _ in 0..40 {
        let at = (r.uniform(0.0, 0.9) * SR) as usize;
        let m = (0.12 * SR) as usize;
        let noise = r.standard_normal_n(m);
        let fc = r.uniform(400.0, 1400.0);
        let hit = mul(&lp(&noise, fc, SR), &env(m, SR, 0.001, 0.05, 4.0));
        let g = r.uniform(0.3, 0.9);
        let d = (-(at as f64) / SR * 1.5).exp();
        for (i, h) in hit.iter().enumerate() {
            if at + i < n {
                roll[at + i] += h * g * d;
            }
        }
    }
    let x: Vec<f64> = lp(&roll, 1800.0, SR)
        .iter()
        .zip(&t)
        .map(|(v, t)| v * 1f64.min(t / 0.02))
        .collect();
    save(&dir, "crumble.wav", &x, SR, 0.65);

    // A dust plume billowing out.
    let w = whoosh(r, 1.3, 200.0, 900.0, false);
    save(&dir, "whoosh.wav", &lp(&w, 2500.0, SR), SR, 0.5);

    // The ground slam: a big low boom, then dust rushing out.
    let b = boom(r, 1.2, 80.0, 30.0, 120.0, 2.5);
    let w = whoosh(r, 1.2, 250.0, 1100.0, false);
    let x: Vec<f64> = b.iter().zip(&w).map(|(b, w)| b + w * 0.5).collect();
    save(&dir, "slam.wav", &lp(&x, 1500.0, SR), SR, 0.75);

    // A punch through the air.
    let w = whoosh(r, 0.3, 300.0, 900.0, true);
    save(&dir, "swing.wav", &lp(&w, 2000.0, SR), SR, 0.4);

    // A new building complete: three soft rising notes (F, A, C) with a
    // gentle bell tone; slow attack so a few in a row stay pleasant.
    let n = (1.4 * SR) as usize;
    let t = arange_t(n, SR);
    let mut chime = vec![0.0; n];
    for (i, m) in [77, 81, 84].iter().enumerate() {
        let start = (i as f64 * 0.11 * SR) as usize;
        let tt = &t[..n - start];
        let e = env(tt.len(), SR, 0.012, 0.6, 3.0);
        for (j, t) in tt.iter().enumerate() {
            let mut s = 0.0;
            for (k, a) in [(1.0, 1.0), (2.0, 0.25), (3.0, 0.08)] {
                s += (2.0 * PI * note(*m) * k * t).sin() * a;
            }
            chime[start + j] += s * e[j];
        }
    }
    save(&dir, "chime.wav", &lp(&chime, 6000.0, SR), SR, 0.5);

    // Together: a bright major chord swelling, with a sparkle.
    let n = (1.6 * SR) as usize;
    let t = arange_t(n, SR);
    let x: Vec<f64> = t
        .iter()
        .map(|t| {
            let swell = 1f64.min(t / 0.25) * (-0f64.max(t - 0.5) * 2.0).exp();
            let mut chord = 0.0;
            for m in [65, 69, 72, 77] {
                chord += (2.0 * PI * note(m) * t).sin();
            }
            let mut sp = 0.0;
            for (m, r) in [(89, 6.0), (93, 7.5)] {
                sp += (2.0 * PI * note(m) * t).sin() * (0.5 + 0.5 * (2.0 * PI * r * t).sin());
            }
            (chord + sp * 0.25) * swell
        })
        .collect();
    save(&dir, "together.wav", &lp(&x, 6000.0, SR), SR, 0.55);

    // --- Music (22.05 kHz) ----------------------------------------------
    let total = (BARS as f64 * 4.0 * BEAT * MR) as usize;
    let mut mix = Loop::new(total);
    let place = |mix: &mut Loop, sig: &[f64], at_beats: f64, gain: f64| {
        mix.place(sig, (at_beats * BEAT * MR) as usize, gain);
    };
    // F - Dm - Bb - C, two bars each.
    let chords = [(53, 57, 60), (50, 53, 57), (46, 50, 53), (48, 52, 55)];
    for bar in 0..BARS {
        let (root, third, fifth) = chords[(bar / 2) % 4];
        for beat in 0..4 {
            let at = bar * 4 + beat;
            let atf = at as f64;
            // Bass: root on 1 and 3, fifth on the off-beats.
            let m = if beat % 2 == 0 { root - 12 } else { fifth - 12 };
            let bass = lp(
                &tone(m, BEAT * 0.9, &[(1.0, 1.0), (2.0, 0.3)], 0.01, BEAT * 0.5),
                600.0,
                MR,
            );
            place(&mut mix, &bass, atf, 0.5);
            // Marimba ostinato in eighths.
            for (k, mm) in [root + 12, fifth + 12].iter().enumerate() {
                let up = if (at + k) % 4 == 3 { 5 } else { 0 };
                let s = tone(mm + up, 0.3, &[(1.0, 1.0), (4.0, 0.25)], 0.002, 0.12);
                place(&mut mix, &s, atf + k as f64 * 0.5, 0.22);
            }
            // Kit: a soft kick on 1 and 3, a brushed snare on 2 and 4, shaker.
            if beat % 2 == 0 {
                let n = (0.25 * MR) as usize;
                let tt = arange_t(n, MR);
                let f: Vec<f64> = tt
                    .iter()
                    .map(|t| 110.0 * (-t * 20.0).exp() + 45.0)
                    .collect();
                let k = mul(&phase_sin(&f, MR), &env(n, MR, 0.002, 0.12, 3.0));
                place(&mut mix, &k, atf, 0.5);
            } else {
                let n = (0.2 * MR) as usize;
                let s = mul(
                    &bp(&r.standard_normal_n(n), 1200.0, 5000.0, MR),
                    &env(n, MR, 0.003, 0.08, 4.0),
                );
                place(&mut mix, &s, atf, 0.18);
            }
            for k in 0..2 {
                let n = (0.06 * MR) as usize;
                let s = mul(
                    &hp(&r.standard_normal_n(n), 6000.0, MR),
                    &env(n, MR, 0.001, 0.03, 4.0),
                );
                place(&mut mix, &s, atf + k as f64 * 0.5 + 0.25, 0.06);
            }
        }
        // A gentle pad on each chord change.
        if bar % 2 == 0 {
            let mut pad: Vec<f64> = Vec::new();
            for m in [root, third, fifth] {
                let s = tone(
                    m + 12,
                    BEAT * 8.0,
                    &[(1.0, 1.0), (2.0, 0.2)],
                    0.6,
                    BEAT * 6.0,
                );
                if pad.is_empty() {
                    pad = s.iter().map(|v| 0.0 + v).collect();
                } else {
                    for (p, v) in pad.iter_mut().zip(&s) {
                        *p += v;
                    }
                }
            }
            place(&mut mix, &lp(&pad, 1800.0, MR), (bar * 4) as f64, 0.12);
        }
    }
    save(&dir, "music.wav", &mix.buf, MR, 0.6);
}
