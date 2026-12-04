//! The fiesta band's song in parts (wake.rs `Stem`): the Day of the
//! Dead's tune (an original son in the mariachi style: D major, 6/8
//! against 3/4, the sesquialtera) made from code, no samples, as five
//! stems of one loop, so each musician woken brings in its part and the
//! round builds up as one song: the guitarrón's bass, the vihuela's
//! strum, the big drum (bombo, a rim, a zapateado flourish), the violins
//! (the tune, then long notes under the trumpets), the trumpets (answers,
//! then the tune).
//!
//! The parts are written by an ignored test (Rust, like the game):
//! `cargo test -p zombie-party make_stems -- --ignored` writes
//! `target/stems/*.wav` (16-bit mono, 16 kHz, the same length each), then
//! encoded to `assets/stem_*.ogg` (`make_stems`). All
//! share one gain, so played together at the same volume they mix as
//! written.

#![cfg(test)]

use std::f32::consts::TAU;

use crate::party::Rand;

pub const RATE: u32 = 16_000;
const EIGHTH: f32 = 0.19;
const BARS: usize = 16;

fn total() -> usize {
    (BARS as f32 * 6.0 * EIGHTH * RATE as f32).round() as usize
}

fn note(m: f32) -> f32 {
    440.0 * 2f32.powf((m - 69.0) / 12.0)
}

/// An attack ramp, then an exponential release.
fn env(n: usize, attack: f32, release: f32, curve: f32) -> Vec<f32> {
    let r = RATE as f32;
    let a = ((attack * r) as usize).clamp(1, n.max(1));
    let rel = (release * r).max(1.0);
    (0..n)
        .map(|i| {
            if i < a {
                i as f32 / a as f32
            } else {
                (-curve * (i - a) as f32 / rel).exp()
            }
        })
        .collect()
}

/// A second-order Butterworth filter (the bilinear transform's biquad).
fn biquad(x: &[f32], cutoff: f32, high: bool) -> Vec<f32> {
    let r = RATE as f32;
    let f = cutoff.min(r * 0.5 * 0.99);
    let w = TAU * f / r;
    let (s, c) = w.sin_cos();
    let alpha = s / (2.0 * std::f32::consts::FRAC_1_SQRT_2);
    let (b0, b1, b2) = if high {
        ((1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0)
    } else {
        ((1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0)
    };
    let (a0, a1, a2) = (1.0 + alpha, -2.0 * c, 1.0 - alpha);
    let (b0, b1, b2, a1, a2) = (b0 / a0, b1 / a0, b2 / a0, a1 / a0, a2 / a0);
    let (mut x1, mut x2, mut y1, mut y2) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    x.iter()
        .map(|&v| {
            let y = b0 * v + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2;
            x2 = x1;
            x1 = v;
            y2 = y1;
            y1 = y;
            y
        })
        .collect()
}

fn lowpass(x: &[f32], cutoff: f32) -> Vec<f32> {
    biquad(x, cutoff, false)
}

fn bandpass(x: &[f32], lo: f32, hi: f32) -> Vec<f32> {
    biquad(&lowpass(x, hi), lo, true)
}

fn mul(a: &[f32], b: &[f32]) -> Vec<f32> {
    a.iter().zip(b).map(|(x, y)| x * y).collect()
}

/// A plucked string (Karplus-Strong): a noise burst in a delay line that
/// rings and darkens.
fn string(rng: &mut Rand, m: f32, secs: f32, bright: f32, decay: f32) -> Vec<f32> {
    let n = (secs * RATE as f32) as usize;
    let p = ((RATE as f32 / note(m)) as usize).max(2);
    let noise: Vec<f32> = (0..p).map(|_| rng.range(-1.0, 1.0) * 0.8).collect();
    let mut buf = lowpass(&noise, 2000.0 + 6000.0 * bright);
    let k = 0.5 + 0.49 * bright.min(1.0);
    let damp = (-1.0 / (decay * note(m))).exp();
    let mut out = vec![0.0; n];
    for (i, o) in out.iter_mut().enumerate() {
        let j = i % p;
        let next = buf[(i + 1) % p];
        *o = buf[j];
        buf[j] = damp * (k * buf[j] + (1.0 - k) * next);
    }
    mul(&out, &env(n, 0.002, secs, 1.5))
}

/// A vihuela's quick strum: the chord's strings a few ms apart.
fn strum(rng: &mut Rand, chord: &[f32], secs: f32, down: bool, bright: f32) -> Vec<f32> {
    let n = (secs * RATE as f32) as usize;
    let mut s = vec![0.0; n];
    let order: Vec<f32> = if down {
        chord.to_vec()
    } else {
        chord.iter().rev().copied().collect()
    };
    for (i, &m) in order.iter().enumerate() {
        let at = (i as f32 * 0.008 * RATE as f32) as usize;
        let st = string(rng, m, secs, bright, 0.6);
        for (k, v) in st.iter().enumerate() {
            if at + k < n {
                s[at + k] += v;
            }
        }
    }
    s
}

/// A bowed violin: a bright sawtooth with vibrato, a soft bow attack.
fn violin(m: f32, secs: f32) -> Vec<f32> {
    let n = (secs * RATE as f32) as usize;
    let r = RATE as f32;
    let mut ph = 0.0f32;
    let saw: Vec<f32> = (0..n)
        .map(|i| {
            let t = i as f32 / r;
            let f = note(m) * (1.0 + 0.006 * (TAU * 5.8 * t).sin() * (t / 0.15).min(1.0));
            ph = (ph + f / r).fract();
            2.0 * ph - 1.0
        })
        .collect();
    let a = bandpass(&saw, 250.0, 5000.0);
    let b = bandpass(&saw, 2500.0, 3500.0);
    let s: Vec<f32> = a.iter().zip(&b).map(|(x, y)| x + 0.3 * y).collect();
    mul(&s, &env(n, 0.04, secs * 0.8, 1.2))
}

/// A trumpet: bright harmonics (below the Nyquist), a crisp attack, a
/// little vibrato on long notes.
fn trumpet(m: f32, secs: f32, bright: f32) -> Vec<f32> {
    let n = (secs * RATE as f32) as usize;
    let r = RATE as f32;
    let mut ph = 0.0f32;
    let s: Vec<f32> = (0..n)
        .map(|i| {
            let t = i as f32 / r;
            let f = note(m) * (1.0 + 0.004 * (TAU * 5.5 * t).sin() * (t / 0.25).min(1.0));
            ph += TAU * f / r;
            let mut v = 0.0;
            for k in 1..10 {
                if f * k as f32 > r * 0.45 {
                    break;
                }
                let kf = k as f32;
                v += (ph * kf + kf).sin() * (1.0 / kf) * (bright * 2.0 / kf).min(1.0);
            }
            v
        })
        .collect();
    mul(
        &lowpass(&s, 1800.0 + 3500.0 * bright),
        &env(n, 0.015, secs * 0.7, 1.6),
    )
}

/// The big drum (bombo): a falling thump with a soft click.
fn bombo(rng: &mut Rand) -> Vec<f32> {
    let n = (0.45 * RATE as f32) as usize;
    let r = RATE as f32;
    let mut ph = 0.0f32;
    (0..n)
        .map(|i| {
            let t = i as f32 / r;
            let f = 55.0 + 70.0 * (-t * 18.0).exp();
            ph += TAU * f / r;
            ph.sin() * (-t * 7.5).exp() + rng.range(-1.0, 1.0) * 0.25 * (-t * 160.0).exp()
        })
        .collect()
}

/// A rim tap (or a stamp, darker): a short band of noise.
fn tap(rng: &mut Rand, dark: bool) -> Vec<f32> {
    let n = (0.09 * RATE as f32) as usize;
    let noise: Vec<f32> = (0..n).map(|_| rng.range(-1.0, 1.0)).collect();
    let (lo, hi) = if dark {
        (180.0, 1400.0)
    } else {
        (1200.0, 5200.0)
    };
    let b = bandpass(&noise, lo, hi);
    let e = env(n, 0.001, 0.03, 2.0);
    mul(&b, &e)
}

/// Adds `sig` into `dst` from `at` eighths (wrapping round the loop).
fn place(dst: &mut [f32], sig: &[f32], at_eighths: f32, gain: f32) {
    let len = dst.len();
    let start = (at_eighths * EIGHTH * RATE as f32) as usize % len;
    for (k, v) in sig.iter().enumerate() {
        dst[(start + k) % len] += v * gain;
    }
}

/// The five parts, in `Stem::ALL` order.
pub fn stems() -> [Vec<f32>; 5] {
    let mut rng = Rand::new(1102);
    let n = total();
    let mut out: [Vec<f32>; 5] = std::array::from_fn(|_| vec![0.0; n]);
    let d: [f32; 4] = [62.0, 66.0, 69.0, 74.0];
    let g: [f32; 4] = [62.0, 67.0, 71.0, 74.0];
    let a7: [f32; 4] = [61.0, 64.0, 67.0, 69.0];
    let prog = [d, d, a7, a7, a7, a7, d, d, d, g, d, a7, d, g, a7, d];
    let root = |c: [f32; 4]| {
        if c == d {
            (38.0, 45.0)
        } else if c == g {
            (43.0, 38.0)
        } else {
            (33.0, 40.0)
        }
    };
    let tune: [&[(f32, f32, f32)]; 16] = [
        &[
            (0.0, 74.0, 2.0),
            (2.0, 76.0, 1.0),
            (3.0, 78.0, 2.0),
            (5.0, 76.0, 1.0),
        ],
        &[(0.0, 74.0, 3.0), (3.0, 69.0, 3.0)],
        &[
            (0.0, 73.0, 2.0),
            (2.0, 74.0, 1.0),
            (3.0, 76.0, 2.0),
            (5.0, 73.0, 1.0),
        ],
        &[(0.0, 69.0, 3.0), (3.0, 71.0, 2.0), (5.0, 73.0, 1.0)],
        &[
            (0.0, 76.0, 2.0),
            (2.0, 78.0, 1.0),
            (3.0, 79.0, 2.0),
            (5.0, 78.0, 1.0),
        ],
        &[(0.0, 76.0, 3.0), (3.0, 73.0, 3.0)],
        &[
            (0.0, 74.0, 2.0),
            (2.0, 73.0, 1.0),
            (3.0, 71.0, 2.0),
            (5.0, 73.0, 1.0),
        ],
        &[(0.0, 74.0, 6.0)],
        &[
            (0.0, 78.0, 1.0),
            (1.0, 81.0, 2.0),
            (3.0, 78.0, 1.0),
            (4.0, 74.0, 2.0),
        ],
        &[(0.0, 79.0, 3.0), (3.0, 83.0, 3.0)],
        &[(0.0, 81.0, 2.0), (2.0, 78.0, 1.0), (3.0, 74.0, 3.0)],
        &[(0.0, 76.0, 3.0), (3.0, 73.0, 3.0)],
        &[
            (0.0, 78.0, 1.0),
            (1.0, 81.0, 2.0),
            (3.0, 78.0, 1.0),
            (4.0, 74.0, 2.0),
        ],
        &[(0.0, 79.0, 2.0), (2.0, 81.0, 1.0), (3.0, 83.0, 3.0)],
        &[
            (0.0, 81.0, 2.0),
            (2.0, 79.0, 1.0),
            (3.0, 76.0, 2.0),
            (5.0, 73.0, 1.0),
        ],
        &[(0.0, 74.0, 6.0)],
    ];
    let third = |m: f32| match m as i32 {
        74 => 71.0,
        76 => 73.0,
        78 => 74.0,
        69 => 66.0,
        73 => 69.0,
        71 => 67.0,
        79 => 76.0,
        81 => 78.0,
        83 => 79.0,
        _ => m - 3.0,
    };
    for bar in 0..BARS {
        let chord = prog[bar];
        let (ra, rb) = root(chord);
        let at = bar as f32 * 6.0;
        let six_eight = bar % 2 == 0;
        let beats: &[f32] = if six_eight {
            &[0.0, 3.0]
        } else {
            &[0.0, 2.0, 4.0]
        };
        // The guitarrón.
        for (k, &e) in beats.iter().enumerate() {
            let s = lowpass(
                &string(
                    &mut rng,
                    if k % 2 == 0 { ra } else { rb },
                    EIGHTH * 2.5,
                    0.5,
                    1.2,
                ),
                1200.0,
            );
            place(&mut out[0], &s, at + e, 0.75);
        }
        // The vihuela, every eighth, accented on the beats.
        for e in 0..6 {
            let acc = beats.contains(&(e as f32));
            let up: Vec<f32> = chord.iter().map(|m| m + 12.0).collect();
            let s = strum(&mut rng, &up, EIGHTH * 0.9, e % 2 == 0, 1.4);
            place(
                &mut out[1],
                &s,
                at + e as f32,
                if acc { 0.32 } else { 0.16 },
            );
        }
        // The big drum: the bombo on the beats, a rim between; a zapateado
        // flourish to close each half.
        for e in 0..6 {
            if beats.contains(&(e as f32)) {
                place(
                    &mut out[2],
                    &bombo(&mut rng),
                    at + e as f32,
                    if e == 0 { 0.7 } else { 0.5 },
                );
            } else {
                place(&mut out[2], &tap(&mut rng, false), at + e as f32, 0.16);
            }
        }
        if bar == 7 || bar == 15 {
            for k in 0..6 {
                place(
                    &mut out[2],
                    &tap(&mut rng, true),
                    at + 3.0 + k as f32 * 0.5,
                    0.3 + 0.05 * k as f32,
                );
            }
        }
        // The violins: the tune (bars 0-7), then long notes under the
        // trumpets.
        if bar < 8 {
            for &(e, m, l) in tune[bar] {
                place(&mut out[3], &violin(m, EIGHTH * l * 0.95), at + e, 0.22);
                place(
                    &mut out[3],
                    &violin(third(m), EIGHTH * l * 0.95),
                    at + e,
                    0.15,
                );
            }
        } else {
            place(&mut out[3], &violin(chord[1] + 12.0, EIGHTH * 5.8), at, 0.1);
            place(
                &mut out[3],
                &violin(chord[2] + 12.0, EIGHTH * 5.8),
                at,
                0.08,
            );
        }
        // The trumpets: little answers (bars 0-7), then the tune.
        if bar < 8 {
            if bar % 4 == 3 {
                for (k, &m) in [chord[2] + 12.0, chord[3] + 12.0].iter().enumerate() {
                    place(
                        &mut out[4],
                        &trumpet(m, EIGHTH * 0.9, 1.0),
                        at + 4.0 + k as f32,
                        0.17,
                    );
                    place(
                        &mut out[4],
                        &trumpet(third(m), EIGHTH * 0.9, 1.0),
                        at + 4.0 + k as f32,
                        0.12,
                    );
                }
            }
        } else {
            for &(e, m, l) in tune[bar] {
                place(&mut out[4], &trumpet(m, EIGHTH * l * 0.9, 1.0), at + e, 0.2);
                place(
                    &mut out[4],
                    &trumpet(third(m), EIGHTH * l * 0.9, 1.0),
                    at + e,
                    0.14,
                );
            }
        }
    }
    // One gain for all: the whole band at full volume peaks at 0.9.
    let peak = (0..n)
        .map(|i| out.iter().map(|s| s[i]).sum::<f32>().abs())
        .fold(0.0f32, f32::max)
        .max(1e-6);
    let k = 0.9 / peak;
    for s in &mut out {
        for v in s.iter_mut() {
            *v *= k;
        }
    }
    out
}

/// The Monster Ball's waltz (an original tune in G major, 3/4, a gentle
/// lilt) in the same five places as the fiesta's parts: the double bass
/// (pizzicato on one), the harp ("pah, pah" on two and three, a rippled
/// arpeggio closing each phrase), the timpani (a soft stroke on one, a
/// triangle on three), the violins (the tune, then a high descant), the
/// horns (warm chords, then the tune an octave down).
pub const BALL_BEAT: f32 = 0.42;
const BALL_BARS: usize = 16;

pub fn ball_total() -> usize {
    (BALL_BARS as f32 * 3.0 * BALL_BEAT * RATE as f32).round() as usize
}

/// Adds `sig` into `dst` from `at` beats (wrapping round the loop).
fn place_beats(dst: &mut [f32], sig: &[f32], at_beats: f32, gain: f32) {
    let len = dst.len();
    let start = (at_beats * BALL_BEAT * RATE as f32) as usize % len;
    for (k, v) in sig.iter().enumerate() {
        dst[(start + k) % len] += v * gain;
    }
}

/// A soft horn: a few round harmonics, a slow swell.
fn horn(m: f32, secs: f32) -> Vec<f32> {
    let n = (secs * RATE as f32) as usize;
    let r = RATE as f32;
    let mut ph = 0.0f32;
    let s: Vec<f32> = (0..n)
        .map(|i| {
            let t = i as f32 / r;
            let f = note(m) * (1.0 + 0.003 * (TAU * 5.0 * t).sin() * (t / 0.3).min(1.0));
            ph += TAU * f / r;
            ph.sin() + 0.45 * (2.0 * ph).sin() + 0.18 * (3.0 * ph).sin() + 0.06 * (4.0 * ph).sin()
        })
        .collect();
    mul(&lowpass(&s, 1400.0), &env(n, 0.08, secs * 0.8, 1.2))
}

/// A timpani stroke: a tuned thump that blooms a moment.
fn timpani(rng: &mut Rand, m: f32) -> Vec<f32> {
    let n = (0.9 * RATE as f32) as usize;
    let r = RATE as f32;
    let mut ph = 0.0f32;
    (0..n)
        .map(|i| {
            let t = i as f32 / r;
            let f = note(m) * (1.0 + 0.08 * (-t * 30.0).exp());
            ph += TAU * f / r;
            (ph.sin() + 0.3 * (1.5 * ph).sin()) * (-t * 4.0).exp() * (t / 0.004).min(1.0)
                + rng.range(-1.0, 1.0) * 0.12 * (-t * 90.0).exp()
        })
        .collect()
}

/// A triangle's ting.
fn ting(m: f32) -> Vec<f32> {
    let n = (0.6 * RATE as f32) as usize;
    let r = RATE as f32;
    (0..n)
        .map(|i| {
            let t = i as f32 / r;
            ((TAU * note(m) * t).sin() + 0.4 * (TAU * note(m) * 2.76 * t).sin()) * (-t * 6.0).exp()
        })
        .collect()
}

/// The ball's five parts, in `Stem::ALL` order.
pub fn ball_stems() -> [Vec<f32>; 5] {
    let mut rng = Rand::new(2311);
    let n = ball_total();
    let mut out: [Vec<f32>; 5] = std::array::from_fn(|_| vec![0.0; n]);
    let g: [f32; 4] = [55.0, 59.0, 62.0, 67.0];
    let d7: [f32; 4] = [54.0, 57.0, 60.0, 62.0];
    let c: [f32; 4] = [55.0, 60.0, 64.0, 67.0];
    let prog = [g, g, d7, d7, d7, d7, g, g, c, c, g, g, d7, d7, d7, g];
    let root = |ch: [f32; 4]| {
        if ch == g {
            43.0
        } else if ch == c {
            36.0
        } else {
            38.0
        }
    };
    // The tune: (beat, note, beats).
    let tune: [&[(f32, f32, f32)]; 16] = [
        &[(0.0, 74.0, 2.0), (2.0, 71.0, 1.0)],
        &[(0.0, 67.0, 3.0)],
        &[(0.0, 69.0, 2.0), (2.0, 72.0, 1.0)],
        &[(0.0, 74.0, 3.0)],
        &[(0.0, 72.0, 1.0), (1.0, 71.0, 1.0), (2.0, 69.0, 1.0)],
        &[(0.0, 66.0, 2.0), (2.0, 69.0, 1.0)],
        &[(0.0, 72.0, 2.0), (2.0, 71.0, 1.0)],
        &[(0.0, 67.0, 3.0)],
        &[(0.0, 79.0, 2.0), (2.0, 76.0, 1.0)],
        &[(0.0, 72.0, 3.0)],
        &[(0.0, 74.0, 2.0), (2.0, 71.0, 1.0)],
        &[(0.0, 67.0, 3.0)],
        &[(0.0, 72.0, 1.0), (1.0, 74.0, 1.0), (2.0, 76.0, 1.0)],
        &[(0.0, 74.0, 2.0), (2.0, 69.0, 1.0)],
        &[(0.0, 72.0, 2.0), (2.0, 66.0, 1.0)],
        &[(0.0, 67.0, 3.0)],
    ];
    // A third below, in G major (D, G, A: a minor third; the rest major).
    let third = |m: f32| match (m as i32).rem_euclid(12) {
        2 | 7 | 9 => m - 3.0,
        _ => m - 4.0,
    };
    for bar in 0..BALL_BARS {
        let ch = prog[bar];
        let at = bar as f32 * 3.0;
        // The double bass: the root on one, the fifth every other bar.
        let bass = if bar % 2 == 0 {
            root(ch)
        } else {
            root(ch) + 7.0
        };
        place_beats(
            &mut out[0],
            &lowpass(&string(&mut rng, bass, BALL_BEAT * 1.6, 0.4, 1.0), 900.0),
            at,
            0.8,
        );
        // The harp.
        let up: Vec<f32> = ch.iter().map(|m| m + 12.0).collect();
        if bar % 4 == 3 {
            let arp = [up[0], up[1], up[2], up[3], up[0] + 12.0];
            for (k, &m) in arp.iter().enumerate() {
                place_beats(
                    &mut out[1],
                    &string(&mut rng, m, BALL_BEAT * 2.0, 1.0, 1.4),
                    at + k as f32 * 0.5,
                    0.2,
                );
            }
        } else {
            for b in [1.0, 2.0] {
                place_beats(
                    &mut out[1],
                    &strum(&mut rng, &up[1..], BALL_BEAT * 0.9, true, 1.0),
                    at + b,
                    0.22,
                );
            }
        }
        // The timpani on one (softer every other bar), a triangle on three.
        place_beats(
            &mut out[2],
            &timpani(&mut rng, root(ch) + 12.0),
            at,
            if bar % 2 == 0 { 0.5 } else { 0.32 },
        );
        place_beats(&mut out[2], &ting(96.0), at + 2.0, 0.08);
        // The violins: the tune, then a high descant.
        if bar < 8 {
            for &(b, m, l) in tune[bar] {
                place_beats(&mut out[3], &violin(m, BALL_BEAT * l * 0.95), at + b, 0.22);
            }
        } else {
            place_beats(&mut out[3], &violin(ch[3] + 12.0, BALL_BEAT * 2.9), at, 0.1);
            place_beats(
                &mut out[3],
                &violin(third(ch[3] + 12.0), BALL_BEAT * 2.9),
                at,
                0.07,
            );
        }
        // The horns: warm chords, then the tune an octave down.
        if bar < 8 {
            for &m in &ch[1..] {
                place_beats(&mut out[4], &horn(m, BALL_BEAT * 2.8), at, 0.08);
            }
        } else {
            for &(b, m, l) in tune[bar] {
                place_beats(
                    &mut out[4],
                    &horn(m - 12.0, BALL_BEAT * l * 0.95),
                    at + b,
                    0.2,
                );
                place_beats(
                    &mut out[4],
                    &horn(third(m) - 12.0, BALL_BEAT * l * 0.95),
                    at + b,
                    0.12,
                );
            }
        }
    }
    let peak = (0..n)
        .map(|i| out.iter().map(|s| s[i]).sum::<f32>().abs())
        .fold(0.0f32, f32::max)
        .max(1e-6);
    let k = 0.9 / peak;
    for s in &mut out {
        for v in s.iter_mut() {
            *v *= k;
        }
    }
    out
}

/// The mummies' dance (an original tune on D in the hijaz mode, 4/4 over
/// the maqsum rhythm, light-footed), in the fiesta's five places: the oud
/// (the bass line, plucked), the harp (rippled chords), the frame drums
/// (doum and tek, a sistrum's shimmer), the fiddles (the tune, then a
/// drone and answers), the horns (long calls, then the tune low).
pub const TOMB_BEAT: f32 = 0.36;
const TOMB_BARS: usize = 16;

pub fn tomb_total() -> usize {
    (TOMB_BARS as f32 * 4.0 * TOMB_BEAT * RATE as f32).round() as usize
}

fn place_tomb(dst: &mut [f32], sig: &[f32], at_beats: f32, gain: f32) {
    let len = dst.len();
    let start = (at_beats * TOMB_BEAT * RATE as f32) as usize % len;
    for (k, v) in sig.iter().enumerate() {
        dst[(start + k) % len] += v * gain;
    }
}

/// A frame drum's doum: a deep soft thump.
fn doum(rng: &mut Rand) -> Vec<f32> {
    let n = (0.4 * RATE as f32) as usize;
    let r = RATE as f32;
    let mut ph = 0.0f32;
    (0..n)
        .map(|i| {
            let t = i as f32 / r;
            let f = 70.0 + 40.0 * (-t * 25.0).exp();
            ph += TAU * f / r;
            ph.sin() * (-t * 9.0).exp() + rng.range(-1.0, 1.0) * 0.15 * (-t * 120.0).exp()
        })
        .collect()
}

/// A sistrum's shimmer: high jingles.
fn sistrum(rng: &mut Rand) -> Vec<f32> {
    let n = (0.25 * RATE as f32) as usize;
    let noise: Vec<f32> = (0..n).map(|_| rng.range(-1.0, 1.0)).collect();
    mul(&bandpass(&noise, 4000.0, 7000.0), &env(n, 0.002, 0.12, 2.0))
}

/// The tomb's five parts, in `Stem::ALL` order.
pub fn tomb_stems() -> [Vec<f32>; 5] {
    let mut rng = Rand::new(4407);
    let n = tomb_total();
    let mut out: [Vec<f32>; 5] = std::array::from_fn(|_| vec![0.0; n]);
    let d: [f32; 3] = [62.0, 66.0, 69.0];
    let cm: [f32; 3] = [60.0, 63.0, 67.0];
    let gm: [f32; 3] = [62.0, 67.0, 70.0];
    let prog = [d, d, cm, d, gm, gm, cm, d, gm, gm, cm, d, d, d, cm, d];
    let root = |c: [f32; 3]| {
        if c == d {
            38.0
        } else if c == cm {
            36.0
        } else {
            43.0
        }
    };
    let a: &[(f32, f32, f32)] = &[
        (0.0, 69.0, 1.0),
        (1.0, 70.0, 0.5),
        (1.5, 69.0, 0.5),
        (2.0, 66.0, 1.0),
        (3.0, 67.0, 1.0),
    ];
    let b: &[(f32, f32, f32)] = &[(0.0, 69.0, 3.0), (3.0, 66.0, 1.0)];
    let c: &[(f32, f32, f32)] = &[
        (0.0, 67.0, 1.0),
        (1.0, 66.0, 0.5),
        (1.5, 63.0, 0.5),
        (2.0, 62.0, 2.0),
    ];
    let e: &[(f32, f32, f32)] = &[(0.0, 62.0, 4.0)];
    let f: &[(f32, f32, f32)] = &[
        (0.0, 74.0, 1.0),
        (1.0, 72.0, 1.0),
        (2.0, 70.0, 1.0),
        (3.0, 69.0, 1.0),
    ];
    let g: &[(f32, f32, f32)] = &[(0.0, 70.0, 2.0), (2.0, 69.0, 2.0)];
    let h: &[(f32, f32, f32)] = &[
        (0.0, 67.0, 1.0),
        (1.0, 66.0, 1.0),
        (2.0, 63.0, 1.0),
        (3.0, 66.0, 1.0),
    ];
    let i2: &[(f32, f32, f32)] = &[(0.0, 72.0, 2.0), (2.0, 74.0, 2.0)];
    let tune = [a, b, c, e, f, g, h, e, f, i2, h, e, a, b, c, e];
    for bar in 0..TOMB_BARS {
        let ch = prog[bar];
        let at = bar as f32 * 4.0;
        // The oud: the root on one, the fifth on three, little runs.
        place_tomb(
            &mut out[0],
            &lowpass(
                &string(&mut rng, root(ch), TOMB_BEAT * 1.6, 0.6, 1.0),
                1400.0,
            ),
            at,
            0.75,
        );
        place_tomb(
            &mut out[0],
            &lowpass(
                &string(&mut rng, root(ch) + 7.0, TOMB_BEAT * 1.4, 0.6, 1.0),
                1400.0,
            ),
            at + 2.0,
            0.55,
        );
        place_tomb(
            &mut out[0],
            &lowpass(
                &string(&mut rng, root(ch) + 12.0, TOMB_BEAT * 0.6, 0.7, 0.8),
                1600.0,
            ),
            at + 3.5,
            0.35,
        );
        // The harp: the chord rippled up on one and three.
        for (k, &m) in ch.iter().enumerate() {
            for b in [0.0, 2.0] {
                place_tomb(
                    &mut out[1],
                    &string(&mut rng, m + 12.0, TOMB_BEAT * 1.8, 1.0, 1.2),
                    at + b + k as f32 * 0.17,
                    0.16,
                );
            }
        }
        // The frame drums: maqsum - doum, tek, -, tek, doum, -, tek, -
        // (in eighths), the sistrum on two and four.
        for (e8, doum_hit) in [
            (0.0, true),
            (1.0, false),
            (3.0, false),
            (4.0, true),
            (6.0, false),
        ] {
            let sig = if doum_hit {
                doum(&mut rng)
            } else {
                tap(&mut rng, false)
            };
            place_tomb(
                &mut out[2],
                &sig,
                at + e8 * 0.5,
                if doum_hit { 0.6 } else { 0.22 },
            );
        }
        for b in [1.0, 3.0] {
            place_tomb(&mut out[2], &sistrum(&mut rng), at + b, 0.1);
        }
        // The fiddles: the tune, then a drone with answers.
        if bar < 8 {
            for &(b, m, l) in tune[bar] {
                place_tomb(&mut out[3], &violin(m, TOMB_BEAT * l * 0.95), at + b, 0.22);
            }
        } else {
            place_tomb(
                &mut out[3],
                &violin(ch[0] + 12.0, TOMB_BEAT * 3.9),
                at,
                0.09,
            );
            if bar % 2 == 1 {
                place_tomb(
                    &mut out[3],
                    &violin(ch[2] + 12.0, TOMB_BEAT * 0.9),
                    at + 3.0,
                    0.14,
                );
            }
        }
        // The horns: long calls, then the tune an octave down.
        if bar < 8 {
            if bar % 4 == 3 {
                place_tomb(
                    &mut out[4],
                    &trumpet(ch[2], TOMB_BEAT * 1.8, 0.5),
                    at + 2.0,
                    0.14,
                );
                place_tomb(
                    &mut out[4],
                    &trumpet(ch[0] + 12.0, TOMB_BEAT * 1.8, 0.5),
                    at + 2.0,
                    0.1,
                );
            }
        } else {
            for &(b, m, l) in tune[bar] {
                place_tomb(
                    &mut out[4],
                    &trumpet(m - 12.0, TOMB_BEAT * l * 0.9, 0.55),
                    at + b,
                    0.2,
                );
            }
        }
    }
    let peak = (0..n)
        .map(|i| out.iter().map(|s| s[i]).sum::<f32>().abs())
        .fold(0.0f32, f32::max)
        .max(1e-6);
    let k = 0.9 / peak;
    for s in &mut out {
        for v in s.iter_mut() {
            *v *= k;
        }
    }
    out
}

/// The ghosts' garden nocturne (an original lullaby in F, 3/4, slow and
/// gentle under the moon), in the fiesta's five places: the cello (long
/// bowed roots), the harp (rippled chords), the chimes (a music box's
/// bells), the violins (the tune, then a soft descant), the flutes (warm
/// held notes, then the tune).
pub const GARDEN_BEAT: f32 = 0.5;
const GARDEN_BARS: usize = 16;

pub fn garden_total() -> usize {
    (GARDEN_BARS as f32 * 3.0 * GARDEN_BEAT * RATE as f32).round() as usize
}

fn place_garden(dst: &mut [f32], sig: &[f32], at_beats: f32, gain: f32) {
    let len = dst.len();
    let start = (at_beats * GARDEN_BEAT * RATE as f32) as usize % len;
    for (k, v) in sig.iter().enumerate() {
        dst[(start + k) % len] += v * gain;
    }
}

/// The garden's five parts, in `Stem::ALL` order.
pub fn garden_stems() -> [Vec<f32>; 5] {
    let mut rng = Rand::new(6113);
    let n = garden_total();
    let mut out: [Vec<f32>; 5] = std::array::from_fn(|_| vec![0.0; n]);
    let f: [f32; 3] = [65.0, 69.0, 72.0];
    let bb: [f32; 3] = [65.0, 70.0, 74.0];
    let c: [f32; 3] = [64.0, 67.0, 72.0];
    let dm: [f32; 3] = [62.0, 65.0, 69.0];
    let prog = [f, f, bb, f, dm, bb, c, c, f, f, bb, f, dm, c, f, f];
    let root = |ch: [f32; 3]| {
        if ch == f {
            41.0
        } else if ch == bb {
            46.0
        } else if ch == c {
            48.0
        } else {
            50.0
        }
    };
    let tune: [&[(f32, f32, f32)]; 16] = [
        &[(0.0, 72.0, 2.0), (2.0, 69.0, 1.0)],
        &[(0.0, 65.0, 3.0)],
        &[(0.0, 70.0, 2.0), (2.0, 74.0, 1.0)],
        &[(0.0, 72.0, 3.0)],
        &[(0.0, 69.0, 1.0), (1.0, 70.0, 1.0), (2.0, 72.0, 1.0)],
        &[(0.0, 74.0, 2.0), (2.0, 70.0, 1.0)],
        &[(0.0, 72.0, 2.0), (2.0, 67.0, 1.0)],
        &[(0.0, 67.0, 3.0)],
        &[(0.0, 77.0, 2.0), (2.0, 76.0, 1.0)],
        &[(0.0, 72.0, 3.0)],
        &[(0.0, 74.0, 2.0), (2.0, 77.0, 1.0)],
        &[(0.0, 72.0, 3.0)],
        &[(0.0, 69.0, 1.0), (1.0, 70.0, 1.0), (2.0, 74.0, 1.0)],
        &[(0.0, 72.0, 2.0), (2.0, 67.0, 1.0)],
        &[(0.0, 69.0, 2.0), (2.0, 67.0, 1.0)],
        &[(0.0, 65.0, 3.0)],
    ];
    for bar in 0..GARDEN_BARS {
        let ch = prog[bar];
        let at = bar as f32 * 3.0;
        // The cello: the root, bowed long.
        place_garden(
            &mut out[0],
            &lowpass(&violin(root(ch) + 12.0, GARDEN_BEAT * 2.9), 1500.0),
            at,
            0.2,
        );
        // The harp: the chord rippled up on one.
        for (k, &m) in ch
            .iter()
            .chain(std::iter::once(&(ch[0] + 12.0)))
            .enumerate()
        {
            place_garden(
                &mut out[1],
                &string(&mut rng, m + 12.0, GARDEN_BEAT * 2.4, 1.0, 1.4),
                at + k as f32 * 0.2,
                0.15,
            );
        }
        // The chimes: a music box's bells on two and three, high.
        place_garden(&mut out[2], &ting(ch[1] + 24.0), at + 1.0, 0.1);
        place_garden(&mut out[2], &ting(ch[2] + 24.0), at + 2.0, 0.08);
        // The violins: the tune, then a soft descant.
        if bar < 8 {
            for &(b, m, l) in tune[bar] {
                place_garden(&mut out[3], &violin(m, GARDEN_BEAT * l * 0.95), at + b, 0.2);
            }
        } else {
            place_garden(
                &mut out[3],
                &violin(ch[2] + 12.0, GARDEN_BEAT * 2.9),
                at,
                0.08,
            );
        }
        // The flutes: warm held notes, then the tune.
        if bar < 8 {
            place_garden(
                &mut out[4],
                &horn(ch[2] + 12.0, GARDEN_BEAT * 2.8),
                at,
                0.07,
            );
        } else {
            for &(b, m, l) in tune[bar] {
                place_garden(
                    &mut out[4],
                    &horn(m + 12.0, GARDEN_BEAT * l * 0.95),
                    at + b,
                    0.16,
                );
            }
        }
    }
    let peak = (0..n)
        .map(|i| out.iter().map(|s| s[i]).sum::<f32>().abs())
        .fold(0.0f32, f32::max)
        .max(1e-6);
    let k = 0.9 / peak;
    for s in &mut out {
        for v in s.iter_mut() {
            *v *= k;
        }
    }
    out
}

/// The zombies' block party (an original street-band tune in C, 4/4, a
/// bouncy second line), in the fiesta's five places: the tuba (the bass,
/// walking), the banjo (bright off-beat chops), the drums (kick, snare on
/// two and four, a hi-hat), the saxophones (the tune, then riffs), the
/// trombones (stabs, then the tune low).
pub const BLOCK_BEAT: f32 = 0.5;
const BLOCK_BARS: usize = 16;

pub fn block_total() -> usize {
    (BLOCK_BARS as f32 * 4.0 * BLOCK_BEAT * RATE as f32).round() as usize
}

fn place_block(dst: &mut [f32], sig: &[f32], at_beats: f32, gain: f32) {
    let len = dst.len();
    let start = (at_beats * BLOCK_BEAT * RATE as f32) as usize % len;
    for (k, v) in sig.iter().enumerate() {
        dst[(start + k) % len] += v * gain;
    }
}

/// The block party's five parts, in `Stem::ALL` order.
pub fn block_stems() -> [Vec<f32>; 5] {
    let mut rng = Rand::new(8821);
    let n = block_total();
    let mut out: [Vec<f32>; 5] = std::array::from_fn(|_| vec![0.0; n]);
    let c: [f32; 3] = [60.0, 64.0, 67.0];
    let f: [f32; 3] = [60.0, 65.0, 69.0];
    let g7: [f32; 3] = [59.0, 62.0, 65.0];
    let am: [f32; 3] = [60.0, 64.0, 69.0];
    let prog = [c, c, f, c, c, am, g7, c, f, f, c, am, f, g7, c, c];
    let root = |ch: [f32; 3]| {
        if ch == c {
            36.0
        } else if ch == f {
            41.0
        } else if ch == g7 {
            43.0
        } else {
            45.0
        }
    };
    let a: &[(f32, f32, f32)] = &[
        (0.0, 72.0, 1.0),
        (1.0, 76.0, 0.5),
        (1.5, 79.0, 1.0),
        (2.5, 76.0, 0.5),
        (3.0, 79.0, 1.0),
    ];
    let b: &[(f32, f32, f32)] = &[
        (0.0, 81.0, 1.5),
        (1.5, 79.0, 0.5),
        (2.0, 76.0, 1.0),
        (3.0, 72.0, 1.0),
    ];
    let cc: &[(f32, f32, f32)] = &[
        (0.0, 74.0, 1.0),
        (1.0, 76.0, 1.0),
        (2.0, 77.0, 0.5),
        (2.5, 76.0, 0.5),
        (3.0, 74.0, 1.0),
    ];
    let d: &[(f32, f32, f32)] = &[(0.0, 72.0, 3.0)];
    let tune = [a, b, cc, d, a, b, cc, d, cc, cc, a, b, cc, b, a, d];
    for bar in 0..BLOCK_BARS {
        let ch = prog[bar];
        let at = bar as f32 * 4.0;
        // The tuba: root, fifth, walking up to the next.
        for (b, m) in [
            (0.0, root(ch)),
            (1.0, root(ch) + 7.0),
            (2.0, root(ch) + 12.0),
            (3.0, root(ch) + 7.0),
        ] {
            place_block(&mut out[0], &horn(m, BLOCK_BEAT * 0.8), at + b, 0.35);
        }
        // The banjo: chops on the off-beats.
        for b in [0.5, 1.5, 2.5, 3.5] {
            let up: Vec<f32> = ch.iter().map(|m| m + 12.0).collect();
            place_block(
                &mut out[1],
                &strum(&mut rng, &up, BLOCK_BEAT * 0.35, true, 1.6),
                at + b,
                0.2,
            );
        }
        // The drums.
        for b in [0.0, 2.0, 2.75] {
            place_block(
                &mut out[2],
                &bombo(&mut rng),
                at + b,
                if b == 2.75 { 0.35 } else { 0.6 },
            );
        }
        for b in [1.0, 3.0] {
            place_block(&mut out[2], &tap(&mut rng, true), at + b, 0.45);
        }
        for e in 0..8 {
            place_block(
                &mut out[2],
                &tap(&mut rng, false),
                at + e as f32 * 0.5,
                if e % 2 == 1 { 0.14 } else { 0.08 },
            );
        }
        // The saxophones: the tune, then riffs.
        if bar < 8 {
            for &(b, m, l) in tune[bar] {
                place_block(
                    &mut out[3],
                    &trumpet(m - 12.0, BLOCK_BEAT * l * 0.9, 0.6),
                    at + b,
                    0.2,
                );
            }
        } else if bar % 2 == 1 {
            for (k, &m) in ch.iter().enumerate() {
                place_block(
                    &mut out[3],
                    &trumpet(m, BLOCK_BEAT * 0.4, 0.6),
                    at + 2.0 + k as f32 * 0.5,
                    0.15,
                );
            }
        }
        // The trombones: stabs, then the tune low.
        if bar < 8 {
            place_block(
                &mut out[4],
                &trumpet(ch[1] - 12.0, BLOCK_BEAT * 0.6, 0.4),
                at + 3.5,
                0.18,
            );
        } else {
            for &(b, m, l) in tune[bar] {
                place_block(
                    &mut out[4],
                    &trumpet(m - 24.0, BLOCK_BEAT * l * 0.9, 0.45),
                    at + b,
                    0.2,
                );
            }
        }
    }
    let peak = (0..n)
        .map(|i| out.iter().map(|s| s[i]).sum::<f32>().abs())
        .fold(0.0f32, f32::max)
        .max(1e-6);
    let k = 0.9 / peak;
    for s in &mut out {
        for v in s.iter_mut() {
            *v *= k;
        }
    }
    out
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

/// Where `make_stems` writes the parts (16-bit WAV), before they're
/// encoded for the package.
fn wav_out(name: &str) -> std::path::PathBuf {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join("stems");
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name.replace(".ogg", ".wav"))
}

/// Writes every place's parts as WAV (`target/stems/`), checked one loop
/// each (the same length); they're then encoded to Ogg Vorbis for the
/// package (smaller: about 80 KB each instead of 640), all alike, so they
/// stay in step:
/// `for f in target/stems/*.wav; do ffmpeg -i $f -c:a libvorbis -q:a 4 assets/$(basename ${f%.wav}).ogg; done`.
#[test]
#[ignore]
fn make_stems() {
    use crate::creature::Creature;
    for (c, parts, total) in [
        (Creature::Skeletons, stems(), total()),
        (Creature::Monsters, ball_stems(), ball_total()),
        (Creature::Mummies, tomb_stems(), tomb_total()),
        (Creature::Ghosts, garden_stems(), garden_total()),
        (Creature::Zombies, block_stems(), block_total()),
    ] {
        for (s, samples) in crate::wake::Stem::ALL.iter().zip(parts) {
            assert_eq!(samples.len(), total);
            std::fs::write(wav_out(s.asset_for(c)), wav(&samples)).unwrap();
        }
    }
}

/// The parts are in the package for every place on the fiesta loop, as Ogg
/// Vorbis, all one loop per place (the same length: their granule
/// positions at the end alike), each with sound in it.
#[test]
fn the_stems_are_one_loop() {
    use crate::creature::Creature;
    for (c, total) in [
        (Creature::Skeletons, total()),
        (Creature::Monsters, ball_total()),
        (Creature::Mummies, tomb_total()),
        (Creature::Ghosts, garden_total()),
        (Creature::Zombies, block_total()),
    ] {
        for s in crate::wake::Stem::ALL {
            let name = s.asset_for(c);
            let b = std::fs::read(asset(name)).unwrap_or_else(|_| panic!("{name} (make_stems)"));
            assert_eq!(&b[0..4], b"OggS", "{name}");
            assert!(b.len() > 8_000, "{name} is nearly empty");
            // The last page's granule position: the samples in the stream.
            let last = b.windows(4).rposition(|w| w == b"OggS").unwrap();
            let granule = u64::from_le_bytes(b[last + 6..last + 14].try_into().unwrap());
            assert_eq!(granule as usize, total, "{name}");
        }
    }
}
