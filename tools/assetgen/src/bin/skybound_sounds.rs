//! Synthesizes Skybound's sounds and music into
//! game-modules/skybound/assets/ (16-bit mono WAV). Like the other games'
//! generators, everything is made from code (no samples), so it is ours to
//! ship.
//!
//! - shimmer.wav: catching wisps. A seamless 8 s loop of soft, sparse
//!   high twinkles (rounded celesta-like grains on a C major pentatonic an
//!   octave above the music, with no sharp onsets) over a
//!   faint airy wash. The game plays it silently and turns it up with the
//!   catch rate: it swells while you're catching a cluster and fades after
//!   it, instead of one chime per wisp.
//! - run.wav: a run of catches ends: one gentle two-note bell (G6 over C6),
//!   warm, with a long soft tail.
//! - call.wav: the guardian bird calls before a turn (two soft plucked notes
//!   rising a fourth, with a gentle vibrato).
//! - ring.wav: through a wind ring (a soft rush into a plucked major chord).
//! - flock_ring.wav: the whole flock through one ring (a rising plucked
//!   arpeggio over a warm swell).
//! - together.wav: the flock came together (a soft major chord bloom).
//! - whoosh.wav: into someone's slipstream (a filtered rush past the ear).
//! - swell.wav: bursting out of the cloud bank (a broad rising pad).
//! - shutter.wav: the family photo (a camera's click and wind-on).
//! - wind.wav: the wind while flying (a seamless loop of filtered noise
//!   with slow gusts).
//! - music.wav: the night's music (A minor-ish modal pad, 72 bpm, 32 bars:
//!   slow chords, a music-box melody, a far choir-like drone). Seamless,
//!   at 22.05 kHz.
//!
//! usage: cargo run --release --bin skybound_sounds [-- --out DIR]
//! (from tools/assetgen)

use std::f64::consts::PI;
use std::path::Path;

use assetgen::*;

const SR: f64 = 44100.0;

fn save(dir: &Path, name: &str, x: &[f64], rate: f64, gain: f64) {
    save_wav(dir, name, &normalize(x, gain), rate as u32);
}

fn secs(s: f64, rate: f64) -> Vec<f64> {
    t(s, rate)
}

fn lp(x: &[f64], fc: f64, rate: f64) -> Vec<f64> {
    lowpass(x, fc, rate, 2)
}

fn bp(x: &[f64], lo: f64, hi: f64, rate: f64) -> Vec<f64> {
    bandpass(x, lo, hi, rate, 2)
}

fn scale(x: &[f64], g: f64) -> Vec<f64> {
    x.iter().map(|v| g * v).collect()
}

/// A small soft room: a few damped feedback delays.
fn reverb(x: &[f64], rate: f64, mix: f64) -> Vec<f64> {
    let mut out = x.to_vec();
    for (ms, g) in [(29.7, 0.5), (37.1, 0.45), (41.1, 0.4), (43.7, 0.35)] {
        let d = (ms / 1000.0 * rate) as usize;
        // Only the first len(x) samples are kept, so the tail isn't needed.
        let mut y = x.to_vec();
        for i in d..y.len() {
            y[i] += g * y[i - d];
        }
        let f = lp(&y, 3500.0, rate);
        for (o, v) in out.iter_mut().zip(&f) {
            *o += mix * 0.25 * v;
        }
    }
    out
}

/// A soft celesta / kalimba pluck: a sine and a quiet octave, a rounded
/// (raised-cosine) attack, low-passed so nothing is bright.
fn pluck(f: f64, dur: f64, decay: f64, rate: f64) -> Vec<f64> {
    let t = secs(dur, rate);
    let a = (0.008 * rate) as usize;
    let ramp = linspace(0.0, PI, a);
    let xe: Vec<f64> = t
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let mut x = (2.0 * PI * f * t).sin()
                + 0.18 * (2.0 * PI * 2.0 * f * t).sin() * (-t / (decay * 0.4)).exp();
            x += 0.04 * (2.0 * PI * 3.0 * f * t).sin() * (-t / (decay * 0.2)).exp();
            let mut e = (-t / decay).exp();
            if i < a {
                e *= 0.5 - 0.5 * ramp[i].cos();
            }
            x * e
        })
        .collect();
    lp(&xe, 3200.0, rate)
}

fn place(out: &mut [f64], x: &[f64], at: f64, rate: f64) {
    let i = (at * rate) as usize;
    let n = x.len().min(out.len() - i);
    for k in 0..n {
        out[i + k] += x[k];
    }
}

fn fade_in(x: &mut [f64], n: usize) {
    for (v, f) in x.iter_mut().zip(linspace(0.0, 1.0, n)) {
        *v *= f;
    }
}

fn hz(s: i32) -> f64 {
    440.0 * 2f64.powf(s as f64 / 12.0)
}

fn note(f: f64, dur: f64, kind: &str, rate: f64) -> Vec<f64> {
    let t = arange_t((dur * rate) as usize, rate);
    let n = t.len();
    match kind {
        "pad" => {
            let x: Vec<f64> = t
                .iter()
                .map(|t| {
                    let mut s = 0.0;
                    for d in [1.0, 1.003, 0.997] {
                        s += (2.0 * PI * f * d * t + 0.2 * (2.0 * PI * 0.3 * t).sin()).sin();
                    }
                    s
                })
                .collect();
            mul(
                &lp(&x, 1400.0, rate),
                &env_ar(n, rate, dur * 0.35, dur * 0.65, 1.5),
            )
        }
        "box" => {
            let e = env_ar(n, rate, 0.003, dur, 3.0);
            t.iter()
                .zip(&e)
                .map(|(t, e)| {
                    ((2.0 * PI * f * t).sin()
                        + 0.3 * (2.0 * PI * f * 3.0 * t).sin() * (-t * 6.0).exp())
                        * e
                })
                .collect()
        }
        _ => {
            let x: Vec<f64> = t
                .iter()
                .map(|t| (2.0 * PI * f * t).sin() + 0.5 * (2.0 * PI * f * 2.0 * t).sin())
                .collect();
            mul(&lp(&x, 600.0, rate), &env_ar(n, rate, 0.4, dur, 1.0))
        }
    }
}

fn main() {
    let dir = out_dir("skybound");
    let mut rng = Rng::new(23);

    // --- Effects -----------------------------------------------------------

    // The catch shimmer: a seamless loop of sparse soft twinkles and air.
    let lp_secs = 8.0;
    let n = (lp_secs * SR) as usize;
    let mut x = vec![0.0; n];
    let sc: Vec<f64> = [0, 2, 4, 7, 9, 12, 14, 16]
        .iter()
        .map(|k| 1046.5 * 2f64.powf(*k as f64 / 12.0))
        .collect();
    let mut at = 0.0;
    while at < lp_secs {
        let f = sc[rng.below(sc.len())] * 2f64.powf(rng.uniform(-0.05, 0.05) / 12.0);
        let gain = rng.uniform(0.25, 0.5);
        let mut g = scale(&pluck(f, 0.7, 0.22, SR), 1.0);
        for v in g.iter_mut() {
            *v *= gain;
        }
        fade_in(&mut g, (0.012 * SR) as usize);
        let i = (at * SR) as usize;
        for (k, v) in g.iter().enumerate() {
            x[(k + i) % n] += v;
        }
        at += rng.uniform(0.11, 0.19);
    }
    let sr = SR as usize;
    let air = highpass(
        &lp(&rng.standard_normal_n(n + sr), 9000.0, SR),
        3000.0,
        SR,
        2,
    );
    let x: Vec<f64> = (0..n)
        .map(|i| {
            x[i] + air[sr + i] * (0.04 * (1.0 + 0.3 * (2.0 * PI * i as f64 / n as f64 * 2.0).sin()))
        })
        .collect();
    let mut xx = x.clone();
    xx.extend_from_slice(&x);
    // Wrap the reverb's tail round the loop too.
    let y = reverb(&xx, SR, 0.35);
    save(&dir, "shimmer.wav", &y[n..], SR, 0.7);

    // A run of catches ends: one gentle two-note bell.
    let mut x = vec![0.0; (2.2 * SR) as usize];
    place(&mut x, &pluck(1046.5, 2.0, 0.7, SR), 0.0, SR);
    place(&mut x, &scale(&pluck(1568.0, 2.0, 0.6, SR), 0.8), 0.09, SR);
    save(&dir, "run.wav", &reverb(&x, SR, 0.35), SR, 0.6);

    // The guardian's call: G5 then C6, gently bending into each.
    let mut x = vec![0.0; (1.3 * SR) as usize];
    for (f, at) in [(783.99, 0.0), (1046.5, 0.22)] {
        let t = secs(0.8, SR);
        let bend: Vec<f64> = t
            .iter()
            .map(|t| 1.0 - 0.02 * (-t / 0.05).exp() + 0.004 * (2.0 * PI * 6.0 * t).sin())
            .collect();
        let mut tone: Vec<f64> = cumsum(&bend)
            .iter()
            .zip(&t)
            .map(|(c, t)| (2.0 * PI * f * c / SR).sin() * (-t / 0.35).exp())
            .collect();
        fade_in(&mut tone, (0.01 * SR) as usize);
        place(&mut x, &lp(&tone, 3000.0, SR), at, SR);
    }
    save(&dir, "call.wav", &reverb(&x, SR, 0.3), SR, 0.5);

    let t = secs(1.4, SR);
    let rush = lp(
        &bp(&rng.standard_normal_n(t.len()), 400.0, 2500.0, SR),
        1800.0,
        SR,
    );
    let mut x: Vec<f64> = rush
        .iter()
        .zip(&t)
        .map(|(r, t)| {
            let s = (PI * clip(t / 0.45, 0.0, 1.0)).sin();
            0.35 * (r * (s * s) * if *t < 0.45 { 1.0 } else { 0.0 })
        })
        .collect();
    for (f, at) in [(523.25, 0.3), (659.25, 0.34), (783.99, 0.38)] {
        place(&mut x, &scale(&pluck(f, 1.0, 0.5, SR), 0.6), at, SR);
    }
    save(&dir, "ring.wav", &reverb(&x, SR, 0.25), SR, 0.6);

    let mut x = vec![0.0; (2.6 * SR) as usize];
    for (k, f) in [523.25, 587.33, 659.25, 783.99, 880.0, 1046.5]
        .iter()
        .enumerate()
    {
        place(
            &mut x,
            &scale(&pluck(*f, 1.4, 0.55, SR), 0.6),
            k as f64 * 0.1,
            SR,
        );
    }
    let t = secs(2.6, SR);
    let pad: Vec<f64> = t
        .iter()
        .map(|t| {
            let mut s = 0.0;
            for f in [261.63, 329.63, 392.0] {
                s += (2.0 * PI * f * t).sin();
            }
            let w = (PI * t / 2.6).sin();
            s * (w * w)
        })
        .collect();
    for (v, p) in x.iter_mut().zip(lp(&pad, 1500.0, SR)) {
        *v += 0.2 * p;
    }
    save(&dir, "flock_ring.wav", &reverb(&x, SR, 0.25), SR, 0.65);

    let t = secs(2.0, SR);
    let chord: Vec<f64> = t
        .iter()
        .map(|t| {
            let mut s = 0.0;
            for (f, a) in [(392.0, 1.0), (493.88, 0.8), (587.33, 0.7), (783.99, 0.4)] {
                s += (2.0 * PI * f * t + 0.3 * (2.0 * PI * 5.0 * t).sin()).sin() * a;
            }
            s
        })
        .collect();
    let c = mul(
        &lp(&chord, 1800.0, SR),
        &env_ar(t.len(), SR, 0.35, 1.6, 2.5),
    );
    save(&dir, "together.wav", &reverb(&c, SR, 0.25), SR, 0.55);

    let t = secs(0.9, SR);
    let sweep = lp(
        &bp(&rng.standard_normal_n(t.len()), 250.0, 2500.0, SR),
        1600.0,
        SR,
    );
    let w: Vec<f64> = sweep
        .iter()
        .zip(&t)
        .map(|(s, t)| {
            let q = (t - 0.32) / 0.18;
            s * (-(q * q)).exp()
        })
        .collect();
    save(&dir, "whoosh.wav", &w, SR, 0.5);

    let t = secs(3.0, SR);
    let pad: Vec<f64> = t
        .iter()
        .map(|t| {
            let rise = 1.0 + t / 3.0;
            let mut s = 0.0;
            for f in [220.0, 277.18, 329.63, 440.0] {
                s += (2.0 * PI * f * rise * t).sin();
            }
            s
        })
        .collect();
    let air = bp(&rng.standard_normal_n(t.len()), 800.0, 6000.0, SR);
    let p = lp(&pad, 2200.0, SR);
    let sw: Vec<f64> = (0..t.len())
        .map(|i| (p[i] + air[i] * 0.2) * (PI * clip(t[i] / 3.0, 0.0, 1.0)).sin().powf(1.5))
        .collect();
    save(&dir, "swell.wav", &sw, SR, 0.75);

    let t = secs(0.45, SR);
    let n = t.len();
    let click = mul(
        &highpass(&rng.standard_normal_n(n), 2000.0, SR, 2),
        &env_ar(n, SR, 0.0005, 0.01, 6.0),
    );
    let wind_on = bp(&rng.standard_normal_n(n), 900.0, 3000.0, SR);
    let ce = env_ar(n, SR, 0.001, 0.04, 5.0);
    let sh: Vec<f64> = (0..n)
        .map(|i| {
            let on = if t[i] > 0.12 && t[i] < 0.36 { 1.0 } else { 0.0 };
            click[i] + wind_on[i] * on * 0.3 + (2.0 * PI * 180.0 * t[i]).sin() * ce[i] * 0.5
        })
        .collect();
    save(&dir, "shutter.wav", &sh, SR, 0.8);

    // The wind: 12 s of filtered noise with slow gusts, cross-faded into a loop.
    let wr = 22050.0;
    let wri = 22050usize;
    let n = 12 * wri;
    let noise = rng.standard_normal_n(n + wri);
    let low = lp(&noise, 500.0, wr);
    let high = bp(&noise, 900.0, 3500.0, wr);
    let w: Vec<f64> = (0..n + wri)
        .map(|i| {
            let t = i as f64 / wr;
            let gust = 0.6 + 0.4 * (2.0 * PI * t / 6.0).sin() * (2.0 * PI * t / 4.0 + 1.0).sin();
            (low[i] + high[i] * 0.25) * gust
        })
        .collect();
    let fade = linspace(0.0, 1.0, wri);
    let mut lo = w[..n].to_vec();
    for i in 0..wri {
        lo[i] = lo[i] * fade[i] + w[n + i] * (1.0 - fade[i]);
    }
    save(&dir, "wind.wav", &lo, wr, 0.5);

    // --- Music: the night (72 bpm, 32 bars of 4) ---------------------------
    let mr = 22050.0;
    let beat = 60.0 / 72.0;
    let bars = 32usize;
    let length = (bars * 4) as f64 * beat;
    let n = (length * mr) as usize;
    let mut music = vec![0.0; n + 10 * 22050];

    // Am - F - C - G, then Am - F - Dm - E (two bars each), round twice.
    let chords: [[i32; 3]; 8] = [
        [0, 3, 7],
        [-4, 0, 3],
        [3, 7, 10],
        [-2, 2, 5],
        [0, 3, 7],
        [-4, 0, 3],
        [-7, -4, 0],
        [-5, -1, 2],
    ];
    for k in 0..bars / 2 {
        let root = chords[k % chords.len()];
        let at = (k * 8) as f64 * beat;
        for s in root {
            place(
                &mut music,
                &scale(&note(hz(s - 12), 8.0 * beat * 1.05, "pad", mr), 0.22),
                at,
                mr,
            );
        }
        place(
            &mut music,
            &scale(&note(hz(root[0] - 24), 8.0 * beat, "drone", mr), 0.25),
            at,
            mr,
        );
    }

    // The music box: a pentatonic tune over the second half of each pass.
    let sc = [0, 3, 5, 7, 10, 12, 15];
    let mut melody_rng = Rng::new(5);
    for k in 0..bars * 2 {
        if (k / 16) % 2 == 0 {
            continue;
        }
        if melody_rng.random() < 0.3 {
            continue;
        }
        let s = sc[melody_rng.below(sc.len())] + 12;
        place(
            &mut music,
            &scale(&note(hz(s), 2.0 * beat, "box", mr), 0.16),
            (k * 2) as f64 * beat,
            mr,
        );
    }

    // Seamless: the tail that ran past the end folds back onto the start.
    let extra = music.len() - n;
    for i in 0..extra {
        music[i] += music[n + i];
    }
    music.truncate(n);
    save(&dir, "music.wav", &music, mr, 0.6);
}
